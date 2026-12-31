use crate::modules::{ModuleId, ModulePayload, RefreshResult};
use crate::runner::CommandRunner;
use crate::safety::{ActionSpec, RiskLevel};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct CoredumpEntry {
    pub time: String,
    pub pid: String,
    pub uid: String,
    pub sig: String,
    pub exe: String,
    pub raw: String,
}

#[derive(Debug, Clone, Default)]
pub struct CoredumpctlState {
    pub dumps: Vec<CoredumpEntry>,
    pub selected: usize,
    pub last_error: Option<String>,
    pub loading: bool,
}

impl CoredumpctlState {
    pub fn filtered_indices(&self, query: &str) -> Vec<usize> {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return (0..self.dumps.len()).collect();
        }
        self.dumps
            .iter()
            .enumerate()
            .filter(|(_, d)| {
                d.exe.to_ascii_lowercase().contains(&q)
                    || d.pid.to_ascii_lowercase().contains(&q)
                    || d.sig.to_ascii_lowercase().contains(&q)
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn selected_dump(&self, query: &str) -> Option<&CoredumpEntry> {
        let indices = self.filtered_indices(query);
        indices
            .get(self.selected)
            .and_then(|&idx| self.dumps.get(idx))
    }

    pub fn clamp_selection(&mut self, query: &str) {
        let len = self.filtered_indices(query).len();
        if len == 0 {
            self.selected = 0;
        } else if self.selected >= len {
            self.selected = len - 1;
        }
    }

    pub fn actions_for_dump(&self, d: &CoredumpEntry) -> Vec<ActionSpec> {
        vec![ActionSpec {
            label: format!("info {}", d.pid),
            description: "Inspect detailed coredump metadata and stack summary".into(),
            program: "coredumpctl".into(),
            args: vec!["info".into(), d.pid.clone(), "--no-pager".into()],
            target: d.pid.clone(),
            risk: RiskLevel::Read,
            input: None,
        }]
    }
}

pub fn fetch(runner: &CommandRunner) -> RefreshResult {
    let args = ["list", "--no-pager", "--no-legend"];
    match runner.run_read("coredumpctl", &args) {
        Ok(out) => {
            if !out.success {
                let msg = if out.stderr.trim().is_empty() {
                    format!("coredumpctl exited with {:?}", out.exit_code)
                } else {
                    out.stderr.trim().to_string()
                };
                return RefreshResult {
                    module_id: ModuleId::Coredumpctl,
                    command_line: out.command_line,
                    elapsed: out.elapsed,
                    payload: Err(msg),
                };
            }
            let dumps = parse_coredumps(&out.stdout);
            RefreshResult {
                module_id: ModuleId::Coredumpctl,
                command_line: out.command_line,
                elapsed: out.elapsed,
                payload: Ok(ModulePayload::Coredumpctl { dumps }),
            }
        }
        Err(e) => RefreshResult {
            module_id: ModuleId::Coredumpctl,
            command_line: format!("coredumpctl {}", args.join(" ")),
            elapsed: Duration::from_millis(0),
            payload: Err(e.to_string()),
        },
    }
}

pub fn parse_coredumps(input: &str) -> Vec<CoredumpEntry> {
    let mut dumps = Vec::new();
    for line in input.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() >= 9 {
            dumps.push(CoredumpEntry {
                time: parts[0..4].join(" "),
                pid: parts[4].to_string(),
                uid: parts[5].to_string(),
                sig: parts[7].to_string(),
                exe: parts[8..].join(" "),
                raw: trimmed.to_string(),
            });
        }
    }
    dumps.reverse();
    dumps
}
