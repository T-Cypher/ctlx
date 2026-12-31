use crate::modules::{ModuleId, ModulePayload, RefreshResult};
use crate::runner::CommandRunner;
use crate::safety::{ActionSpec, RiskLevel};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct LinkEntry {
    pub idx: String,
    pub link: String,
    pub link_type: String,
    pub operational: String,
    pub setup: String,
}

impl LinkEntry {
    pub fn detail_text(&self) -> String {
        format!(
            "Index:       {}\nLink:        {}\nType:        {}\nOperational: {}\nSetup:       {}",
            self.idx, self.link, self.link_type, self.operational, self.setup
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NetworkPreset {
    #[default]
    All,
    Routable,
    Configured,
    Unmanaged,
    Ether,
}

impl NetworkPreset {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Routable,
            Self::Routable => Self::Configured,
            Self::Configured => Self::Unmanaged,
            Self::Unmanaged => Self::Ether,
            Self::Ether => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Routable => "routable",
            Self::Configured => "configured",
            Self::Unmanaged => "unmanaged",
            Self::Ether => "ether",
        }
    }

    pub fn matches(self, l: &LinkEntry) -> bool {
        match self {
            Self::All => true,
            Self::Routable => l.operational == "routable",
            Self::Configured => l.setup == "configured",
            Self::Unmanaged => l.setup == "unmanaged",
            Self::Ether => l.link_type == "ether",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct NetworkctlState {
    pub links: Vec<LinkEntry>,
    pub preset: NetworkPreset,
    pub selected: usize,
    pub warning: Option<String>,
    pub last_error: Option<String>,
    pub loading: bool,
}

impl NetworkctlState {
    pub fn filtered_indices(&self, query: &str) -> Vec<usize> {
        let q = query.trim().to_ascii_lowercase();
        self.links
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                self.preset.matches(l)
                    && (q.is_empty()
                        || l.link.to_ascii_lowercase().contains(&q)
                        || l.link_type.to_ascii_lowercase().contains(&q)
                        || l.operational.to_ascii_lowercase().contains(&q)
                        || l.setup.to_ascii_lowercase().contains(&q))
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn selected_link(&self, query: &str) -> Option<&LinkEntry> {
        let indices = self.filtered_indices(query);
        indices
            .get(self.selected)
            .and_then(|&idx| self.links.get(idx))
    }

    pub fn clamp_selection(&mut self, query: &str) {
        let len = self.filtered_indices(query).len();
        if len == 0 {
            self.selected = 0;
        } else if self.selected >= len {
            self.selected = len - 1;
        }
    }

    pub fn actions_for_link(&self, link: &LinkEntry) -> Vec<ActionSpec> {
        vec![
            ActionSpec {
                label: format!("status {}", link.link),
                description: "Inspect detailed link status and addresses".into(),
                program: "networkctl".into(),
                args: vec!["status".into(), link.link.clone(), "--no-pager".into()],
                target: link.link.clone(),
                risk: RiskLevel::Read,
                input: None,
            },
            ActionSpec {
                label: format!("renew {}", link.link),
                description: "Renew dynamic DHCP lease on this link".into(),
                program: "networkctl".into(),
                args: vec!["renew".into(), link.link.clone()],
                target: link.link.clone(),
                risk: RiskLevel::Mutating,
                input: None,
            },
            ActionSpec {
                label: format!("reconfigure {}", link.link),
                description: "Reconfigure link (may briefly drop connectivity)".into(),
                program: "networkctl".into(),
                args: vec!["reconfigure".into(), link.link.clone()],
                target: link.link.clone(),
                risk: RiskLevel::Critical,
                input: None,
            },
            ActionSpec {
                label: format!("down {}", link.link),
                description: "Bring network interface down (may disconnect SSH)".into(),
                program: "networkctl".into(),
                args: vec!["down".into(), link.link.clone()],
                target: link.link.clone(),
                risk: RiskLevel::Critical,
                input: None,
            },
        ]
    }
}

pub fn fetch(runner: &CommandRunner) -> RefreshResult {
    let args = ["list", "--no-pager", "--no-legend"];
    match runner.run_read("networkctl", &args) {
        Ok(out) => {
            if !out.success {
                let msg = if out.stderr.trim().is_empty() {
                    format!("networkctl exited with {:?}", out.exit_code)
                } else {
                    out.stderr.trim().to_string()
                };
                return RefreshResult {
                    module_id: ModuleId::Networkctl,
                    command_line: out.command_line,
                    elapsed: out.elapsed,
                    payload: Err(msg),
                };
            }
            let links = parse_links(&out.stdout);
            let warning = if !out.stderr.trim().is_empty() {
                Some(out.stderr.trim().to_string())
            } else {
                None
            };
            RefreshResult {
                module_id: ModuleId::Networkctl,
                command_line: out.command_line,
                elapsed: out.elapsed,
                payload: Ok(ModulePayload::Networkctl { links, warning }),
            }
        }
        Err(e) => RefreshResult {
            module_id: ModuleId::Networkctl,
            command_line: format!("networkctl {}", args.join(" ")),
            elapsed: Duration::from_millis(0),
            payload: Err(e.to_string()),
        },
    }
}

pub fn parse_links(input: &str) -> Vec<LinkEntry> {
    let mut links = Vec::new();
    for line in input.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        // Skip warning lines — real link rows start with a numeric index.
        if parts.len() >= 5 && parts[0].chars().all(|c| c.is_ascii_digit()) {
            links.push(LinkEntry {
                idx: parts[0].to_string(),
                link: parts[1].to_string(),
                link_type: parts[2].to_string(),
                operational: parts[3].to_string(),
                setup: parts[4].to_string(),
            });
        }
    }
    links
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_networkctl_links_and_skips_warnings() {
        let fixture = "systemd-networkd is not running, output might be incomplete.\n  1 lo loopback - unmanaged\n  2 enp0s3 ether routable configured\n";
        let links = parse_links(fixture);
        assert_eq!(links.len(), 2);
        assert_eq!(links[0].link, "lo");
        assert_eq!(links[1].operational, "routable");
        assert_eq!(links[1].setup, "configured");
    }
}
