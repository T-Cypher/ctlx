pub mod bootctl;
pub mod coredumpctl;
pub mod hostnamectl;
pub mod journalctl;
pub mod localectl;
pub mod loginctl;
pub mod networkctl;
pub mod resolvectl;
pub mod systemctl;
pub mod timedatectl;

use crate::runner::CommandRunner;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModuleId {
    Systemctl,
    Journalctl,
    Resolvectl,
    Loginctl,
    Hostnamectl,
    Timedatectl,
    Networkctl,
    Localectl,
    Coredumpctl,
    Bootctl,
}

impl ModuleId {
    pub const ALL: [ModuleId; 10] = [
        Self::Systemctl,
        Self::Journalctl,
        Self::Resolvectl,
        Self::Loginctl,
        Self::Hostnamectl,
        Self::Timedatectl,
        Self::Networkctl,
        Self::Localectl,
        Self::Coredumpctl,
        Self::Bootctl,
    ];

    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "systemctl" | "systemd" | "units" => Some(Self::Systemctl),
            "journalctl" | "journal" | "logs" => Some(Self::Journalctl),
            "resolvectl" | "resolve" | "dns" => Some(Self::Resolvectl),
            "loginctl" | "login" | "sessions" => Some(Self::Loginctl),
            "hostnamectl" | "hostname" => Some(Self::Hostnamectl),
            "timedatectl" | "time" | "date" => Some(Self::Timedatectl),
            "networkctl" | "network" | "net" => Some(Self::Networkctl),
            "localectl" | "locale" => Some(Self::Localectl),
            "coredumpctl" | "coredump" | "crashes" => Some(Self::Coredumpctl),
            "bootctl" | "boot" | "efi" => Some(Self::Bootctl),
            _ => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Systemctl => "systemctl",
            Self::Journalctl => "journalctl",
            Self::Resolvectl => "resolvectl",
            Self::Loginctl => "loginctl",
            Self::Hostnamectl => "hostnamectl",
            Self::Timedatectl => "timedatectl",
            Self::Networkctl => "networkctl",
            Self::Localectl => "localectl",
            Self::Coredumpctl => "coredumpctl",
            Self::Bootctl => "bootctl",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Systemctl => "sys",
            Self::Journalctl => "jrn",
            Self::Resolvectl => "dns",
            Self::Loginctl => "lgn",
            Self::Hostnamectl => "hst",
            Self::Timedatectl => "tim",
            Self::Networkctl => "net",
            Self::Localectl => "loc",
            Self::Coredumpctl => "crp",
            Self::Bootctl => "bot",
        }
    }

    pub fn binary_name(self) -> &'static str {
        self.display_name()
    }
}

/// Reusable key-value entry for `*ctl status` style commands.
#[derive(Debug, Clone)]
pub struct KvEntry {
    pub key: String,
    pub value: String,
}

/// Parse lines of the form `   Some Key: Some Value`.
pub fn parse_kv_lines(input: &str) -> Vec<KvEntry> {
    let mut entries = Vec::new();
    for line in input.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim();
            if !key.is_empty() {
                entries.push(KvEntry {
                    key: key.to_string(),
                    value: v.trim().to_string(),
                });
            }
        }
    }
    entries
}

/// Reusable state for simple key-value `*ctl` views.
#[derive(Debug, Clone, Default)]
pub struct KvState {
    pub entries: Vec<KvEntry>,
    pub selected: usize,
    pub raw_output: String,
    pub last_error: Option<String>,
    pub loading: bool,
}

impl KvState {
    pub fn filtered_indices(&self, query: &str) -> Vec<usize> {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return (0..self.entries.len()).collect();
        }
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                e.key.to_ascii_lowercase().contains(&q)
                    || e.value.to_ascii_lowercase().contains(&q)
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn selected_entry(&self, query: &str) -> Option<&KvEntry> {
        let indices = self.filtered_indices(query);
        indices
            .get(self.selected)
            .and_then(|&idx| self.entries.get(idx))
    }

    pub fn clamp_selection(&mut self, query: &str) {
        let len = self.filtered_indices(query).len();
        if len == 0 {
            self.selected = 0;
        } else if self.selected >= len {
            self.selected = len - 1;
        }
    }
}

/// Uniform payload returned by a background refresh worker.
#[derive(Debug, Clone)]
pub enum ModulePayload {
    Systemctl {
        units: Vec<systemctl::UnitEntry>,
        scope: systemctl::UnitScope,
    },
    Journalctl {
        entries: Vec<journalctl::JournalEntry>,
        unit_filter: Option<String>,
        min_priority: Option<u8>,
        boot_offset: i32,
    },
    Resolvectl {
        sections: Vec<resolvectl::ResolveSection>,
        stats_text: String,
    },
    Loginctl {
        sessions: Vec<loginctl::SessionEntry>,
    },
    Networkctl {
        links: Vec<networkctl::LinkEntry>,
        warning: Option<String>,
    },
    Coredumpctl {
        dumps: Vec<coredumpctl::CoredumpEntry>,
    },
    Kv {
        entries: Vec<KvEntry>,
        raw_output: String,
    },
}

#[derive(Debug, Clone)]
pub struct RefreshResult {
    pub module_id: ModuleId,
    pub command_line: String,
    pub elapsed: Duration,
    pub payload: Result<ModulePayload, String>,
}

/// Shared fetcher for `program status` key-value modules.
pub fn fetch_kv(runner: &CommandRunner, module_id: ModuleId, program: &str, args: &[&str]) -> RefreshResult {
    match runner.run_read(program, args) {
        Ok(out) => {
            if !out.success {
                let msg = if out.stderr.trim().is_empty() {
                    format!("{program} exited with {:?}", out.exit_code)
                } else {
                    out.stderr.trim().to_string()
                };
                return RefreshResult {
                    module_id,
                    command_line: out.command_line,
                    elapsed: out.elapsed,
                    payload: Err(msg),
                };
            }
            let entries = parse_kv_lines(&out.stdout);
            RefreshResult {
                module_id,
                command_line: out.command_line,
                elapsed: out.elapsed,
                payload: Ok(ModulePayload::Kv {
                    entries,
                    raw_output: out.stdout.trim().to_string(),
                }),
            }
        }
        Err(e) => RefreshResult {
            module_id,
            command_line: format!("{program} {}", args.join(" ")),
            elapsed: Duration::from_millis(0),
            payload: Err(e.to_string()),
        },
    }
}

/// Snapshot of metadata for a discovered *ctl module.
#[derive(Debug, Clone)]
pub struct ModuleInfo {
    pub id: ModuleId,
    pub available: bool,
}

/// Registry of built-in modules with runtime PATH discovery.
pub struct ModuleRegistry {
    modules: Vec<ModuleInfo>,
}

impl ModuleRegistry {
    pub fn discover() -> Self {
        let modules = ModuleId::ALL
            .into_iter()
            .map(|id| ModuleInfo {
                id,
                available: CommandRunner::is_binary_available(id.binary_name()),
            })
            .collect();
        Self { modules }
    }

    pub fn list(&self) -> &[ModuleInfo] {
        &self.modules
    }

    pub fn index_of(&self, id: ModuleId) -> Option<usize> {
        self.modules.iter().position(|m| m.id == id)
    }

    pub fn get(&self, idx: usize) -> Option<&ModuleInfo> {
        self.modules.get(idx)
    }

    pub fn len(&self) -> usize {
        self.modules.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_kv_lines() {
        let fixture = " Static hostname: devbox\n       Time zone: Etc/UTC (UTC, +0000)\n\n";
        let entries = parse_kv_lines(fixture);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].key, "Static hostname");
        assert_eq!(entries[0].value, "devbox");
        assert_eq!(entries[1].key, "Time zone");
        assert_eq!(entries[1].value, "Etc/UTC (UTC, +0000)");
    }
}
