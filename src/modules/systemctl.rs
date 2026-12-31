use crate::modules::{ModuleId, ModulePayload, RefreshResult};
use crate::runner::CommandRunner;
use crate::safety::{ActionSpec, RiskLevel, is_critical_unit};
use serde::Deserialize;
use std::collections::HashMap;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitScope {
    System,
    User,
}

impl UnitScope {
    pub fn toggle(self) -> Self {
        match self {
            Self::System => Self::User,
            Self::User => Self::System,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::User => "user",
        }
    }

    pub fn flag(self) -> &'static str {
        match self {
            Self::System => "--system",
            Self::User => "--user",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SystemctlPreset {
    #[default]
    All,
    Enabled,
    Disabled,
    Masked,
    Active,
    Failed,
    Services,
    Timers,
    Sockets,
}

impl SystemctlPreset {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Enabled,
            Self::Enabled => Self::Disabled,
            Self::Disabled => Self::Masked,
            Self::Masked => Self::Active,
            Self::Active => Self::Failed,
            Self::Failed => Self::Services,
            Self::Services => Self::Timers,
            Self::Timers => Self::Sockets,
            Self::Sockets => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Enabled => "enabled",
            Self::Disabled => "disabled",
            Self::Masked => "masked",
            Self::Active => "active",
            Self::Failed => "failed",
            Self::Services => "services",
            Self::Timers => "timers",
            Self::Sockets => "sockets",
        }
    }

    pub fn matches(self, u: &UnitEntry) -> bool {
        let state = u.unit_file_state.as_deref().unwrap_or("");
        match self {
            Self::All => true,
            Self::Enabled => state == "enabled" || state == "enabled-runtime",
            Self::Disabled => state == "disabled",
            Self::Masked => state == "masked" || state == "masked-runtime",
            Self::Active => u.active == "active",
            Self::Failed => u.active == "failed",
            Self::Services => u.unit.ends_with(".service"),
            Self::Timers => u.unit.ends_with(".timer"),
            Self::Sockets => u.unit.ends_with(".socket"),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct UnitEntry {
    pub unit: String,
    pub load: String,
    pub active: String,
    pub sub: String,
    #[serde(default)]
    pub description: String,
    #[serde(skip)]
    pub unit_file_state: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct UnitFileEntry {
    unit_file: String,
    state: String,
}

#[derive(Debug, Clone)]
pub struct SystemctlState {
    pub scope: UnitScope,
    pub preset: SystemctlPreset,
    pub units: Vec<UnitEntry>,
    pub selected: usize,
    pub detail_unit: Option<String>,
    pub detail_text: String,
    pub last_error: Option<String>,
    pub loading: bool,
}

impl Default for SystemctlState {
    fn default() -> Self {
        Self {
            scope: UnitScope::System,
            preset: SystemctlPreset::All,
            units: Vec::new(),
            selected: 0,
            detail_unit: None,
            detail_text: String::new(),
            last_error: None,
            loading: false,
        }
    }
}

impl SystemctlState {
    pub fn filtered_indices(&self, query: &str) -> Vec<usize> {
        let q = query.trim().to_ascii_lowercase();
        self.units
            .iter()
            .enumerate()
            .filter(|(_, u)| {
                self.preset.matches(u)
                    && (q.is_empty()
                        || u.unit.to_ascii_lowercase().contains(&q)
                        || u.active.to_ascii_lowercase().contains(&q)
                        || u.sub.to_ascii_lowercase().contains(&q)
                        || u.description.to_ascii_lowercase().contains(&q)
                        || u.unit_file_state
                            .as_deref()
                            .unwrap_or("")
                            .to_ascii_lowercase()
                            .contains(&q))
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn selected_unit(&self, query: &str) -> Option<&UnitEntry> {
        let indices = self.filtered_indices(query);
        indices
            .get(self.selected)
            .and_then(|&idx| self.units.get(idx))
    }

    pub fn clamp_selection(&mut self, query: &str) {
        let len = self.filtered_indices(query).len();
        if len == 0 {
            self.selected = 0;
        } else if self.selected >= len {
            self.selected = len - 1;
        }
    }

    pub fn actions_for_unit(&self, unit: &UnitEntry) -> Vec<ActionSpec> {
        let scope_flag = self.scope.flag().to_string();
        let critical = is_critical_unit(&unit.unit);
        let name = unit.unit.clone();

        let make = |verb: &str, desc: &str, base_risk: RiskLevel| -> ActionSpec {
            let risk = if critical && base_risk != RiskLevel::Read {
                RiskLevel::Critical
            } else {
                base_risk
            };
            ActionSpec {
                label: format!("{verb} {name}"),
                description: if critical && base_risk != RiskLevel::Read {
                    format!("{desc} [protected system unit — double confirm required]")
                } else {
                    desc.to_string()
                },
                program: "systemctl".to_string(),
                args: vec![scope_flag.clone(), verb.to_string(), name.clone()],
                target: name.clone(),
                risk,
                input: None,
            }
        };

        vec![
            make("status", "Inspect unit status output", RiskLevel::Read),
            make("start", "Start the unit", RiskLevel::Mutating),
            make("restart", "Restart the unit", RiskLevel::Mutating),
            make("reload", "Reload unit configuration", RiskLevel::Mutating),
            make("enable", "Enable unit at boot", RiskLevel::Mutating),
            make("stop", "Stop the running unit", RiskLevel::Critical),
            make("disable", "Disable unit at boot", RiskLevel::Critical),
            make(
                "mask",
                "Mask unit so it cannot be started",
                RiskLevel::Critical,
            ),
        ]
    }
}

pub fn fetch(runner: &CommandRunner, scope: UnitScope) -> RefreshResult {
    let args = [
        scope.flag(),
        "list-units",
        "--all",
        "--no-pager",
        "--output=json",
    ];
    match runner.run_read("systemctl", &args) {
        Ok(out) => {
            if !out.success {
                let mut msg = if out.stderr.trim().is_empty() {
                    format!("systemctl exited with {:?}", out.exit_code)
                } else {
                    out.stderr.trim().to_string()
                };
                if scope == UnitScope::User && msg.contains("Failed to connect to bus") {
                    msg.push_str("\n\nNo user systemd bus is active in this session.\nPress 's' to switch back to --system scope.");
                }
                return RefreshResult {
                    module_id: ModuleId::Systemctl,
                    command_line: out.command_line,
                    elapsed: out.elapsed,
                    payload: Err(msg),
                };
            }
            let mut units =
                parse_units_json(&out.stdout).unwrap_or_else(|_| parse_units_plain(&out.stdout));
            if let Ok(uf_out) = runner.run_read(
                "systemctl",
                &[
                    scope.flag(),
                    "list-unit-files",
                    "--no-pager",
                    "--output=json",
                ],
            ) && uf_out.success
            {
                let states = parse_unit_file_states(&uf_out.stdout);
                for u in &mut units {
                    u.unit_file_state = states.get(&u.unit).cloned();
                }
            }
            RefreshResult {
                module_id: ModuleId::Systemctl,
                command_line: out.command_line,
                elapsed: out.elapsed,
                payload: Ok(ModulePayload::Systemctl { units, scope }),
            }
        }
        Err(e) => RefreshResult {
            module_id: ModuleId::Systemctl,
            command_line: format!("systemctl {}", args.join(" ")),
            elapsed: Duration::from_millis(0),
            payload: Err(e.to_string()),
        },
    }
}

pub fn fetch_unit_detail(runner: &CommandRunner, scope: UnitScope, unit: &str) -> (String, String) {
    let args = [scope.flag(), "show", unit, "--no-pager"];
    match runner.run_read("systemctl", &args) {
        Ok(out) if out.success => {
            let keep = [
                "Id",
                "Description",
                "LoadState",
                "ActiveState",
                "SubState",
                "UnitFileState",
                "MainPID",
                "ExecMainStatus",
                "FragmentPath",
                "ActiveEnterTimestamp",
                "MemoryCurrent",
                "TasksCurrent",
                "Result",
            ];
            let mut lines = Vec::new();
            for line in out.stdout.lines() {
                if let Some((k, _)) = line.split_once('=')
                    && keep.contains(&k)
                {
                    lines.push(line.to_string());
                }
            }
            if lines.is_empty() {
                lines = out.stdout.lines().take(25).map(String::from).collect();
            }
            (out.command_line, lines.join("\n"))
        }
        Ok(out) => (out.command_line, out.stderr.trim().to_string()),
        Err(e) => (
            format!("systemctl {} show {unit}", scope.flag()),
            e.to_string(),
        ),
    }
}

pub fn parse_unit_file_states(input: &str) -> HashMap<String, String> {
    let Ok(entries) = serde_json::from_str::<Vec<UnitFileEntry>>(input) else {
        return HashMap::new();
    };
    entries
        .into_iter()
        .map(|e| (e.unit_file, e.state))
        .collect()
}

pub fn parse_units_json(input: &str) -> Result<Vec<UnitEntry>, serde_json::Error> {
    let mut units: Vec<UnitEntry> = serde_json::from_str(input)?;
    units.sort_by(|a, b| a.unit.cmp(&b.unit));
    Ok(units)
}

/// Fallback parser when `--output=json` is unavailable on older systemd versions.
pub fn parse_units_plain(input: &str) -> Vec<UnitEntry> {
    let mut out = Vec::new();
    for line in input.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("UNIT") || trimmed.starts_with('●') {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() >= 4 {
            out.push(UnitEntry {
                unit: parts[0].to_string(),
                load: parts[1].to_string(),
                active: parts[2].to_string(),
                sub: parts[3].to_string(),
                description: if parts.len() > 4 {
                    parts[4..].join(" ")
                } else {
                    String::new()
                },
                unit_file_state: None,
            });
        }
    }
    out.sort_by(|a, b| a.unit.cmp(&b.unit));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_systemctl_json() {
        let fixture = r#"[
            {"unit":"ssh.service","load":"loaded","active":"active","sub":"running","description":"OpenBSD Secure Shell server"},
            {"unit":"cron.service","load":"loaded","active":"inactive","sub":"dead","description":"Regular background program processing daemon"}
        ]"#;
        let units = parse_units_json(fixture).unwrap();
        assert_eq!(units.len(), 2);
        assert_eq!(units[0].unit, "cron.service");
        assert_eq!(units[1].unit, "ssh.service");
    }

    #[test]
    fn escalates_protected_unit_actions_to_critical() {
        let state = SystemctlState::default();
        let ssh = UnitEntry {
            unit: "ssh.service".into(),
            load: "loaded".into(),
            active: "active".into(),
            sub: "running".into(),
            description: "SSH".into(),
            unit_file_state: Some("enabled".into()),
        };
        let actions = state.actions_for_unit(&ssh);
        let restart = actions
            .iter()
            .find(|a| a.label.starts_with("restart"))
            .unwrap();
        assert_eq!(restart.risk, RiskLevel::Critical);
        let status = actions
            .iter()
            .find(|a| a.label.starts_with("status"))
            .unwrap();
        assert_eq!(status.risk, RiskLevel::Read);
    }

    #[test]
    fn parses_systemctl_plain_fallback() {
        let fixture = r#"  UNIT          LOAD   ACTIVE   SUB     DESCRIPTION
  ssh.service   loaded active   running OpenBSD Secure Shell server
● bad.service   loaded failed   failed  Broken demo service
  cron.service  loaded inactive dead    Regular background daemon
"#;
        let units = parse_units_plain(fixture);
        assert_eq!(units.len(), 2);
        assert_eq!(units[0].unit, "cron.service");
        assert_eq!(units[1].unit, "ssh.service");
        assert_eq!(units[1].load, "loaded");
    }

    #[test]
    fn filters_systemctl_presets() {
        let service = UnitEntry {
            unit: "ssh.service".into(),
            load: "loaded".into(),
            active: "active".into(),
            sub: "running".into(),
            description: String::new(),
            unit_file_state: Some("enabled".into()),
        };
        let timer = UnitEntry {
            unit: "apt-daily.timer".into(),
            load: "loaded".into(),
            active: "inactive".into(),
            sub: "dead".into(),
            description: String::new(),
            unit_file_state: Some("disabled".into()),
        };
        let socket = UnitEntry {
            unit: "dbus.socket".into(),
            load: "masked".into(),
            active: "failed".into(),
            sub: "failed".into(),
            description: String::new(),
            unit_file_state: Some("masked".into()),
        };
        assert!(SystemctlPreset::Enabled.matches(&service));
        assert!(!SystemctlPreset::Enabled.matches(&timer));
        assert!(SystemctlPreset::Disabled.matches(&timer));
        assert!(SystemctlPreset::Masked.matches(&socket));
        assert!(SystemctlPreset::Services.matches(&service));
        assert!(SystemctlPreset::Timers.matches(&timer));
        assert!(SystemctlPreset::Sockets.matches(&socket));
        assert!(SystemctlPreset::Failed.matches(&socket));
    }
}
