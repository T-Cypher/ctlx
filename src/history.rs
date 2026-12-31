use crate::runner::CommandRunner;
use crate::safety::{ActionSpec, RiskLevel};
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_HISTORY: usize = 10;

/// Describes how to read the current live value of a setting before reverting.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum StateCheck {
    SystemctlActive { scope: String, unit: String },
    SystemctlEnabled { scope: String, unit: String },
    HostnamectlStatic,
    TimedatectlTimezone,
    TimedatectlNtp,
    LocalectlLocale,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RevertPlan {
    pub program: String,
    pub args: Vec<String>,
    pub target: String,
    pub risk: RiskLevel,
    pub check: StateCheck,
}

impl RevertPlan {
    pub fn to_action_spec(&self, label: String, previous: &str) -> ActionSpec {
        ActionSpec {
            label,
            description: format!("Revert setting back to `{previous}`"),
            program: self.program.clone(),
            args: self.args.clone(),
            target: self.target.clone(),
            risk: self.risk,
            input: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub timestamp_secs: u64,
    pub module: String,
    pub action_label: String,
    pub target: String,
    pub executed_command: String,
    pub previous_value: Option<String>,
    pub new_value: Option<String>,
    pub dry_run: bool,
    pub revert: Option<RevertPlan>,
}

impl HistoryEntry {
    pub fn formatted_time(&self) -> String {
        let hours = (self.timestamp_secs / 3600) % 24;
        let mins = (self.timestamp_secs / 60) % 60;
        let secs = self.timestamp_secs % 60;
        format!("{hours:02}:{mins:02}:{secs:02}")
    }

    pub fn summary(&self) -> String {
        let dry = if self.dry_run { " [DRY]" } else { "" };
        let change = match (&self.previous_value, &self.new_value) {
            (Some(prev), Some(next)) => format!(" ({prev} → {next})"),
            (Some(prev), None) => format!(" (was: {prev})"),
            _ => String::new(),
        };
        format!("{}{dry}{change}", self.action_label)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RevertDecision {
    /// Current live value differs from the saved previous value -> proceed to safety gate.
    NeedsRevert {
        current: String,
        previous: String,
    },
    /// Current live value already matches previous_value -> no revert needed.
    AlreadyRestored {
        value: String,
    },
    /// Action has no automatic revert plan (e.g. vacuum, flush-caches, restart).
    NotRevertible {
        reason: String,
    },
}

/// Compare the live system value against the recorded previous value.
pub fn evaluate_revert(entry: &HistoryEntry, current_value: Option<&str>) -> RevertDecision {
    let Some(ref _plan) = entry.revert else {
        return RevertDecision::NotRevertible {
            reason: "This command is not automatically revertible (no inverse state change).".into(),
        };
    };
    let Some(prev) = entry.previous_value.as_deref() else {
        return RevertDecision::NotRevertible {
            reason: "Previous value was not captured for this change.".into(),
        };
    };
    match current_value {
        Some(curr) if curr.trim() == prev.trim() => RevertDecision::AlreadyRestored {
            value: prev.trim().to_string(),
        },
        Some(curr) => RevertDecision::NeedsRevert {
            current: curr.trim().to_string(),
            previous: prev.trim().to_string(),
        },
        None => RevertDecision::NeedsRevert {
            current: "unknown".into(),
            previous: prev.trim().to_string(),
        },
    }
}

/// Read the current live system value for a given `StateCheck`.
pub fn check_current_value(runner: &CommandRunner, check: &StateCheck) -> Option<String> {
    match check {
        StateCheck::SystemctlActive { scope, unit } => {
            let out = runner
                .run_read("systemctl", &[scope.as_str(), "is-active", unit.as_str()])
                .ok()?;
            let val = out.stdout.trim();
            if val.is_empty() { None } else { Some(val.to_string()) }
        }
        StateCheck::SystemctlEnabled { scope, unit } => {
            let out = runner
                .run_read("systemctl", &[scope.as_str(), "is-enabled", unit.as_str()])
                .ok()?;
            let val = out.stdout.trim();
            if val.is_empty() { None } else { Some(val.to_string()) }
        }
        StateCheck::HostnamectlStatic => {
            let out = runner.run_read("hostnamectl", &["--static"]).ok()?;
            if !out.success {
                return None;
            }
            let val = out.stdout.trim();
            if val.is_empty() { None } else { Some(val.to_string()) }
        }
        StateCheck::TimedatectlTimezone => {
            let out = runner
                .run_read("timedatectl", &["show", "--property=Timezone", "--value"])
                .ok()?;
            if !out.success {
                return None;
            }
            let val = out.stdout.trim();
            if val.is_empty() { None } else { Some(val.to_string()) }
        }
        StateCheck::TimedatectlNtp => {
            let out = runner
                .run_read("timedatectl", &["show", "--property=NTP", "--value"])
                .ok()?;
            if !out.success {
                return None;
            }
            let val = out.stdout.trim();
            if val.is_empty() { None } else { Some(val.to_string()) }
        }
        StateCheck::LocalectlLocale => {
            let out = runner.run_read("localectl", &["status"]).ok()?;
            if !out.success {
                return None;
            }
            for line in out.stdout.lines() {
                if let Some(rest) = line.trim().strip_prefix("System Locale:") {
                    let val = rest.trim();
                    if !val.is_empty() {
                        return Some(val.to_string());
                    }
                }
            }
            None
        }
        StateCheck::None => None,
    }
}

/// Capture `(previous_value, new_value, revert_plan)` before executing an action.
pub fn capture_before_action(
    runner: &CommandRunner,
    action: &ActionSpec,
) -> (Option<String>, Option<String>, Option<RevertPlan>) {
    match action.program.as_str() {
        "systemctl" if action.args.len() >= 3 => {
            let scope = &action.args[0];
            let verb = action.args[1].as_str();
            let unit = &action.args[2];
            match verb {
                "start" | "stop" => {
                    let check = StateCheck::SystemctlActive {
                        scope: scope.clone(),
                        unit: unit.clone(),
                    };
                    let prev = check_current_value(runner, &check);
                    let revert_verb = match prev.as_deref() {
                        Some("active") => Some("start"),
                        Some("inactive") | Some("dead") | Some("failed") => Some("stop"),
                        _ => None,
                    };
                    let new_val = if verb == "start" { "active" } else { "inactive" };
                    let plan = revert_verb.map(|rv| RevertPlan {
                        program: "systemctl".into(),
                        args: vec![scope.clone(), rv.into(), unit.clone()],
                        target: unit.clone(),
                        risk: if rv == "stop" {
                            RiskLevel::Critical
                        } else {
                            RiskLevel::Mutating
                        },
                        check,
                    });
                    (prev, Some(new_val.into()), plan)
                }
                "enable" | "disable" | "mask" => {
                    let check = StateCheck::SystemctlEnabled {
                        scope: scope.clone(),
                        unit: unit.clone(),
                    };
                    let prev = check_current_value(runner, &check);
                    let revert_verb = match prev.as_deref() {
                        Some("enabled") | Some("enabled-runtime") => Some("enable"),
                        Some("disabled") => Some("disable"),
                        Some("masked") => Some("mask"),
                        _ => None,
                    };
                    let plan = revert_verb.map(|rv| {
                        let args = if prev.as_deref() == Some("disabled") && verb == "mask" {
                            vec![scope.clone(), "unmask".into(), unit.clone()]
                        } else {
                            vec![scope.clone(), rv.into(), unit.clone()]
                        };
                        RevertPlan {
                            program: "systemctl".into(),
                            args,
                            target: unit.clone(),
                            risk: RiskLevel::Critical,
                            check,
                        }
                    });
                    let new_val = match verb {
                        "enable" => "enabled",
                        "disable" => "disabled",
                        _ => "masked",
                    };
                    (prev, Some(new_val.into()), plan)
                }
                _ => (None, None, None),
            }
        }
        "hostnamectl" if action.args.first().map(String::as_str) == Some("set-hostname") => {
            let check = StateCheck::HostnamectlStatic;
            let prev = check_current_value(runner, &check);
            let new_val = action.args.get(1).cloned();
            let plan = prev.as_ref().map(|p| RevertPlan {
                program: "hostnamectl".into(),
                args: vec!["set-hostname".into(), p.clone()],
                target: p.clone(),
                risk: RiskLevel::Critical,
                check,
            });
            (prev, new_val, plan)
        }
        "timedatectl" if action.args.first().map(String::as_str) == Some("set-timezone") => {
            let check = StateCheck::TimedatectlTimezone;
            let prev = check_current_value(runner, &check);
            let new_val = action.args.get(1).cloned();
            let plan = prev.as_ref().map(|p| RevertPlan {
                program: "timedatectl".into(),
                args: vec!["set-timezone".into(), p.clone()],
                target: p.clone(),
                risk: RiskLevel::Critical,
                check,
            });
            (prev, new_val, plan)
        }
        "timedatectl" if action.args.first().map(String::as_str) == Some("set-ntp") => {
            let check = StateCheck::TimedatectlNtp;
            let prev = check_current_value(runner, &check);
            let new_val = action.args.get(1).map(|v| {
                if v == "true" {
                    "yes".to_string()
                } else {
                    "no".to_string()
                }
            });
            let plan = prev.as_ref().map(|p| {
                let flag = if p == "yes" { "true" } else { "false" };
                RevertPlan {
                    program: "timedatectl".into(),
                    args: vec!["set-ntp".into(), flag.into()],
                    target: "ntp".into(),
                    risk: if flag == "false" {
                        RiskLevel::Critical
                    } else {
                        RiskLevel::Mutating
                    },
                    check,
                }
            });
            (prev, new_val, plan)
        }
        "localectl" if action.args.first().map(String::as_str) == Some("set-locale") => {
            let check = StateCheck::LocalectlLocale;
            let prev = check_current_value(runner, &check);
            let new_val = action.args.get(1).cloned();
            let plan = prev.as_ref().map(|p| RevertPlan {
                program: "localectl".into(),
                args: vec!["set-locale".into(), p.clone()],
                target: p.clone(),
                risk: RiskLevel::Critical,
                check,
            });
            (prev, new_val, plan)
        }
        _ => (None, None, None),
    }
}

pub struct HistoryStore {
    entries: Vec<HistoryEntry>,
    path: Option<PathBuf>,
}

impl Default for HistoryStore {
    fn default() -> Self {
        Self::load()
    }
}

impl HistoryStore {
    pub fn load() -> Self {
        let path = history_file_path();
        let entries = path
            .as_ref()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str::<Vec<HistoryEntry>>(&raw).ok())
            .map(|mut list| {
                list.truncate(MAX_HISTORY);
                list
            })
            .unwrap_or_default();
        Self { entries, path }
    }

    pub fn entries(&self) -> &[HistoryEntry] {
        &self.entries
    }

    pub fn record(
        &mut self,
        action: &ActionSpec,
        previous_value: Option<String>,
        new_value: Option<String>,
        dry_run: bool,
        revert: Option<RevertPlan>,
    ) {
        let timestamp_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let entry = HistoryEntry {
            timestamp_secs,
            module: action.program.clone(),
            action_label: action.label.clone(),
            target: action.target.clone(),
            executed_command: action.preview_command(),
            previous_value,
            new_value,
            dry_run,
            revert,
        };
        self.entries.insert(0, entry);
        self.entries.truncate(MAX_HISTORY);
        self.save();
    }

    fn save(&self) {
        let Some(ref path) = self.path else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.entries) {
            let _ = fs::write(path, json);
        }
    }
}

fn history_file_path() -> Option<PathBuf> {
    if let Some(xdg) = env::var_os("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(xdg).join("ctlx").join("history.json"));
    }
    env::var_os("HOME").map(|h| {
        PathBuf::from(h)
            .join(".config")
            .join("ctlx")
            .join("history.json")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hostname_entry(prev: &str, new: &str) -> HistoryEntry {
        HistoryEntry {
            timestamp_secs: 3661,
            module: "hostnamectl".into(),
            action_label: format!("set-hostname {new}"),
            target: new.into(),
            executed_command: format!("hostnamectl set-hostname {new}"),
            previous_value: Some(prev.into()),
            new_value: Some(new.into()),
            dry_run: false,
            revert: Some(RevertPlan {
                program: "hostnamectl".into(),
                args: vec!["set-hostname".into(), prev.into()],
                target: prev.into(),
                risk: RiskLevel::Critical,
                check: StateCheck::HostnamectlStatic,
            }),
        }
    }

    #[test]
    fn evaluate_revert_skips_when_already_equal() {
        let entry = hostname_entry("devbox", "testbox");
        assert_eq!(
            evaluate_revert(&entry, Some("devbox")),
            RevertDecision::AlreadyRestored {
                value: "devbox".into()
            }
        );
        assert_eq!(
            evaluate_revert(&entry, Some("testbox")),
            RevertDecision::NeedsRevert {
                current: "testbox".into(),
                previous: "devbox".into()
            }
        );
    }

    #[test]
    fn history_store_caps_at_ten_newest_first() {
        let mut store = HistoryStore {
            entries: Vec::new(),
            path: None,
        };
        for i in 0..15 {
            let action = ActionSpec {
                label: format!("cmd-{i}"),
                description: "test".into(),
                program: "systemctl".into(),
                args: vec!["restart".into(), format!("u{i}.service")],
                target: format!("u{i}.service"),
                risk: RiskLevel::Mutating,
                input: None,
            };
            store.record(&action, None, None, true, None);
        }
        assert_eq!(store.entries().len(), MAX_HISTORY);
        assert_eq!(store.entries()[0].action_label, "cmd-14");
        assert_eq!(store.entries()[9].action_label, "cmd-5");
    }

    #[test]
    fn formatted_time_hh_mm_ss() {
        let entry = hostname_entry("devbox", "testbox");
        assert_eq!(entry.formatted_time(), "01:01:01");
    }
}
