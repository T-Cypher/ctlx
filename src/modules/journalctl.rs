use crate::modules::{ModuleId, ModulePayload, RefreshResult};
use crate::runner::CommandRunner;
use crate::safety::{ActionSpec, RiskLevel};
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct JournalEntry {
    pub timestamp_us: u64,
    pub priority: u8,
    pub unit: String,
    pub identifier: String,
    pub pid: String,
    pub message: String,
    pub raw_preview: String,
}

impl JournalEntry {
    pub fn priority_label(&self) -> &'static str {
        match self.priority {
            0 => "EMERG",
            1 => "ALERT",
            2 => "CRIT",
            3 => "ERR",
            4 => "WARN",
            5 => "NOTE",
            6 => "INFO",
            7 => "DEBUG",
            _ => "UNK",
        }
    }

    pub fn formatted_time(&self) -> String {
        let total_secs = self.timestamp_us / 1_000_000;
        let hours = (total_secs / 3600) % 24;
        let mins = (total_secs / 60) % 60;
        let secs = total_secs % 60;
        format!("{hours:02}:{mins:02}:{secs:02}")
    }

    pub fn source_label(&self) -> String {
        let base = if !self.identifier.is_empty() {
            self.identifier.as_str()
        } else {
            self.unit.as_str()
        };
        if self.pid.is_empty() {
            base.to_string()
        } else {
            format!("{base}[{}]", self.pid)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JournalPreset {
    #[default]
    All,
    Errors,
    Warnings,
    Systemd,
    Kernel,
}

impl JournalPreset {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Errors,
            Self::Errors => Self::Warnings,
            Self::Warnings => Self::Systemd,
            Self::Systemd => Self::Kernel,
            Self::Kernel => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Errors => "errors",
            Self::Warnings => "warnings+",
            Self::Systemd => "systemd",
            Self::Kernel => "kernel",
        }
    }

    pub fn matches(self, e: &JournalEntry) -> bool {
        match self {
            Self::All => true,
            Self::Errors => e.priority <= 3,
            Self::Warnings => e.priority <= 4,
            Self::Systemd => {
                e.unit.starts_with("systemd-") || e.identifier.starts_with("systemd")
            }
            Self::Kernel => e.identifier == "kernel",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct JournalctlState {
    pub entries: Vec<JournalEntry>,
    pub selected: usize,
    pub preset: JournalPreset,
    pub unit_filter: Option<String>,
    pub min_priority: Option<u8>,
    pub boot_offset: i32,
    pub last_error: Option<String>,
    pub loading: bool,
}

impl JournalctlState {
    pub fn filtered_indices(&self, query: &str) -> Vec<usize> {
        let q = query.trim().to_ascii_lowercase();
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                self.preset.matches(e)
                    && (q.is_empty()
                        || e.unit.to_ascii_lowercase().contains(&q)
                        || e.identifier.to_ascii_lowercase().contains(&q)
                        || e.message.to_ascii_lowercase().contains(&q)
                        || e.priority_label().to_ascii_lowercase().contains(&q))
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn selected_entry(&self, query: &str) -> Option<&JournalEntry> {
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

    pub fn cycle_priority(&mut self) {
        self.min_priority = match self.min_priority {
            None => Some(3),    // err and above
            Some(3) => Some(4), // warn and above
            Some(4) => Some(6), // info and above
            _ => None,          // all
        };
    }

    pub fn priority_filter_label(&self) -> &'static str {
        match self.min_priority {
            None => "all",
            Some(3) => "err+",
            Some(4) => "warn+",
            Some(6) => "info+",
            _ => "custom",
        }
    }

    pub fn actions(&self) -> Vec<ActionSpec> {
        vec![
            ActionSpec {
                label: "disk-usage".into(),
                description: "Show total disk space used by journal files".into(),
                program: "journalctl".into(),
                args: vec!["--disk-usage".into()],
                target: "journal".into(),
                risk: RiskLevel::Read,
                input: None,
            },
            ActionSpec {
                label: "rotate".into(),
                description: "Request immediate rotation of journal files".into(),
                program: "journalctl".into(),
                args: vec!["--rotate".into()],
                target: "journal".into(),
                risk: RiskLevel::Mutating,
                input: None,
            },
            ActionSpec {
                label: "vacuum-time <age>".into(),
                description: "Permanently delete archived journal logs older than <age>".into(),
                program: "journalctl".into(),
                args: vec![format!("--vacuum-time={}", crate::safety::INPUT_PLACEHOLDER)],
                target: "journal".into(),
                risk: RiskLevel::Critical,
                input: None,
            }
            .with_input(crate::safety::ActionInputSpec {
                prompt: "Keep logs newer than (e.g. 7d, 2weeks, 1month):".into(),
                placeholder: "7d".into(),
                default_value: "7d".into(),
                target_from_input: true,
            }),
            ActionSpec {
                label: "vacuum-size 500M".into(),
                description: "Permanently shrink archived journal logs to 500M".into(),
                program: "journalctl".into(),
                args: vec!["--vacuum-size=500M".into()],
                target: "journal-500M".into(),
                risk: RiskLevel::Critical,
                input: None,
            },
        ]
    }
}

pub fn fetch(
    runner: &CommandRunner,
    unit_filter: Option<&str>,
    min_priority: Option<u8>,
    boot_offset: i32,
) -> RefreshResult {
    let mut args = vec![
        "-n".to_string(),
        "200".to_string(),
        "--no-pager".to_string(),
        "-o".to_string(),
        "json".to_string(),
    ];
    if boot_offset != 0 {
        args.push("-b".to_string());
        args.push(boot_offset.to_string());
    }
    if let Some(p) = min_priority {
        args.push("-p".to_string());
        args.push(p.to_string());
    }
    if let Some(u) = unit_filter
        && !u.is_empty()
    {
        args.push("-u".to_string());
        args.push(u.to_string());
    }

    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    match runner.run_read("journalctl", &arg_refs) {
        Ok(out) => {
            if !out.success {
                let msg = if out.stderr.trim().is_empty() {
                    format!("journalctl exited with {:?}", out.exit_code)
                } else {
                    out.stderr.trim().to_string()
                };
                return RefreshResult {
                    module_id: ModuleId::Journalctl,
                    command_line: out.command_line,
                    elapsed: out.elapsed,
                    payload: Err(msg),
                };
            }
            let entries = parse_journal_ndjson(&out.stdout);
            RefreshResult {
                module_id: ModuleId::Journalctl,
                command_line: out.command_line,
                elapsed: out.elapsed,
                payload: Ok(ModulePayload::Journalctl {
                    entries,
                    unit_filter: unit_filter.map(String::from),
                    min_priority,
                    boot_offset,
                }),
            }
        }
        Err(e) => RefreshResult {
            module_id: ModuleId::Journalctl,
            command_line: CommandRunner::format_cmd("journalctl", &args),
            elapsed: Duration::from_millis(0),
            payload: Err(e.to_string()),
        },
    }
}

pub fn parse_journal_ndjson(input: &str) -> Vec<JournalEntry> {
    let mut entries = Vec::new();
    for line in input.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let timestamp_us = v
            .get("__REALTIME_TIMESTAMP")
            .and_then(|x| x.as_str())
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let priority = v
            .get("PRIORITY")
            .and_then(|x| x.as_str())
            .and_then(|s| s.parse::<u8>().ok())
            .unwrap_or(6);
        let unit = v
            .get("_SYSTEMD_UNIT")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let identifier = v
            .get("SYSLOG_IDENTIFIER")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let pid = v
            .get("_PID")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let message = decode_message(v.get("MESSAGE"));
        let raw_preview = format!(
            "Time (us): {timestamp_us}\nPriority: {priority}\nUnit: {unit}\nIdentifier: {identifier}\nPID: {pid}\n\n{message}"
        );

        entries.push(JournalEntry {
            timestamp_us,
            priority,
            unit,
            identifier,
            pid,
            message,
            raw_preview,
        });
    }
    // Show newest entries first so users immediately see recent activity.
    entries.reverse();
    entries
}

fn decode_message(val: Option<&Value>) -> String {
    match val {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(bytes)) => {
            let raw: Vec<u8> = bytes
                .iter()
                .filter_map(|b| b.as_u64().and_then(|n| u8::try_from(n).ok()))
                .collect();
            String::from_utf8_lossy(&raw).into_owned()
        }
        Some(other) => other.to_string(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ndjson_with_string_and_byte_array_messages() {
        let fixture = r#"{"__REALTIME_TIMESTAMP":"1700000000000000","PRIORITY":"6","SYSLOG_IDENTIFIER":"sshd","_PID":"42","_SYSTEMD_UNIT":"ssh.service","MESSAGE":"Accepted publickey"}
{"__REALTIME_TIMESTAMP":"1700000001000000","PRIORITY":"3","SYSLOG_IDENTIFIER":"app","_PID":"99","MESSAGE":[72,105]}"#;
        let entries = parse_journal_ndjson(fixture);
        assert_eq!(entries.len(), 2);
        // Reversed: newest first
        assert_eq!(entries[0].message, "Hi");
        assert_eq!(entries[0].priority_label(), "ERR");
        assert_eq!(entries[0].source_label(), "app[99]");
        assert_eq!(entries[1].unit, "ssh.service");
        assert_eq!(entries[1].source_label(), "sshd[42]");
        assert_eq!(entries[1].message, "Accepted publickey");
    }
}
