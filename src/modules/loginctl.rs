use crate::modules::{ModuleId, ModulePayload, RefreshResult};
use crate::runner::CommandRunner;
use crate::safety::{ActionSpec, RiskLevel};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct SessionEntry {
    pub id: String,
    pub uid: String,
    pub user: String,
    pub seat: String,
    pub tty: String,
    pub rest: String,
}

impl SessionEntry {
    pub fn detail_text(&self) -> String {
        format!(
            "Session: {}\nUID:     {}\nUser:    {}\nSeat:    {}\nTTY:     {}\nExtra:   {}",
            self.id, self.uid, self.user, self.seat, self.tty, self.rest
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoginPreset {
    #[default]
    All,
    WithSeat,
    Tty,
}

impl LoginPreset {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::WithSeat,
            Self::WithSeat => Self::Tty,
            Self::Tty => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::WithSeat => "with-seat",
            Self::Tty => "tty",
        }
    }

    pub fn matches(self, s: &SessionEntry) -> bool {
        match self {
            Self::All => true,
            Self::WithSeat => !s.seat.is_empty() && s.seat != "-" && s.seat != "—",
            Self::Tty => !s.tty.is_empty() && s.tty != "-" && s.tty != "—",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct LoginctlState {
    pub sessions: Vec<SessionEntry>,
    pub preset: LoginPreset,
    pub selected: usize,
    pub last_error: Option<String>,
    pub loading: bool,
}

impl LoginctlState {
    pub fn filtered_indices(&self, query: &str) -> Vec<usize> {
        let q = query.trim().to_ascii_lowercase();
        self.sessions
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                self.preset.matches(s)
                    && (q.is_empty()
                        || s.id.to_ascii_lowercase().contains(&q)
                        || s.user.to_ascii_lowercase().contains(&q)
                        || s.seat.to_ascii_lowercase().contains(&q)
                        || s.tty.to_ascii_lowercase().contains(&q))
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn selected_session(&self, query: &str) -> Option<&SessionEntry> {
        let indices = self.filtered_indices(query);
        indices
            .get(self.selected)
            .and_then(|&idx| self.sessions.get(idx))
    }

    pub fn clamp_selection(&mut self, query: &str) {
        let len = self.filtered_indices(query).len();
        if len == 0 {
            self.selected = 0;
        } else if self.selected >= len {
            self.selected = len - 1;
        }
    }

    pub fn actions_for_session(&self, s: &SessionEntry) -> Vec<ActionSpec> {
        vec![
            ActionSpec {
                label: format!("show-session {}", s.id),
                description: "Inspect session properties".into(),
                program: "loginctl".into(),
                args: vec!["show-session".into(), s.id.clone()],
                target: s.id.clone(),
                risk: RiskLevel::Read,
                input: None,
            },
            ActionSpec {
                label: format!("lock-session {}", s.id),
                description: "Lock active screen session".into(),
                program: "loginctl".into(),
                args: vec!["lock-session".into(), s.id.clone()],
                target: s.id.clone(),
                risk: RiskLevel::Mutating,
                input: None,
            },
            ActionSpec {
                label: format!("terminate-session {}", s.id),
                description: "Forcefully terminate login session and its processes".into(),
                program: "loginctl".into(),
                args: vec!["terminate-session".into(), s.id.clone()],
                target: s.id.clone(),
                risk: RiskLevel::Critical,
                input: None,
            },
            ActionSpec {
                label: format!("kill-user {}", s.user),
                description: "Send SIGTERM to all processes owned by this user".into(),
                program: "loginctl".into(),
                args: vec!["kill-user".into(), s.user.clone()],
                target: s.user.clone(),
                risk: RiskLevel::Critical,
                input: None,
            },
        ]
    }
}

pub fn fetch(runner: &CommandRunner) -> RefreshResult {
    let args = ["list-sessions", "--no-pager", "--no-legend"];
    match runner.run_read("loginctl", &args) {
        Ok(out) => {
            if !out.success {
                let msg = if out.stderr.trim().is_empty() {
                    format!("loginctl exited with {:?}", out.exit_code)
                } else {
                    out.stderr.trim().to_string()
                };
                return RefreshResult {
                    module_id: ModuleId::Loginctl,
                    command_line: out.command_line,
                    elapsed: out.elapsed,
                    payload: Err(msg),
                };
            }
            let sessions = parse_sessions(&out.stdout);
            RefreshResult {
                module_id: ModuleId::Loginctl,
                command_line: out.command_line,
                elapsed: out.elapsed,
                payload: Ok(ModulePayload::Loginctl { sessions }),
            }
        }
        Err(e) => RefreshResult {
            module_id: ModuleId::Loginctl,
            command_line: format!("loginctl {}", args.join(" ")),
            elapsed: Duration::from_millis(0),
            payload: Err(e.to_string()),
        },
    }
}

pub fn parse_sessions(input: &str) -> Vec<SessionEntry> {
    let mut sessions = Vec::new();
    for line in input.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() >= 3 {
            sessions.push(SessionEntry {
                id: parts[0].to_string(),
                uid: parts[1].to_string(),
                user: parts[2].to_string(),
                seat: parts.get(3).copied().unwrap_or("—").to_string(),
                tty: parts.get(4).copied().unwrap_or("—").to_string(),
                rest: if parts.len() > 5 {
                    parts[5..].join(" ")
                } else {
                    String::new()
                },
            });
        }
    }
    sessions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_loginctl_sessions() {
        let fixture = "  3 1000 alice seat0 tty2 active\n  c1 0 root - pts/0\n";
        let sessions = parse_sessions(fixture);
        assert_eq!(sessions.len(), 2);
        assert_eq!(sessions[0].id, "3");
        assert_eq!(sessions[0].user, "alice");
        assert_eq!(sessions[0].seat, "seat0");
        assert_eq!(sessions[1].tty, "pts/0");
    }
}
