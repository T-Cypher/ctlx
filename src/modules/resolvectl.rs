use crate::modules::{ModuleId, ModulePayload, RefreshResult};
use crate::runner::CommandRunner;
use crate::safety::{ActionSpec, RiskLevel};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ResolveSection {
    pub title: String,
    pub link_name: Option<String>,
    pub fields: Vec<(String, String)>,
}

impl ResolveSection {
    pub fn field(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }

    pub fn detail_text(&self) -> String {
        let mut lines = Vec::with_capacity(self.fields.len() + 2);
        lines.push(self.title.clone());
        lines.push("─".repeat(self.title.len().max(24)));
        for (k, v) in &self.fields {
            lines.push(format!("{k}: {v}"));
        }
        lines.join("\n")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResolvePreset {
    #[default]
    All,
    Global,
    Links,
    WithDns,
}

impl ResolvePreset {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Global,
            Self::Global => Self::Links,
            Self::Links => Self::WithDns,
            Self::WithDns => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Global => "global",
            Self::Links => "links",
            Self::WithDns => "with-dns",
        }
    }

    pub fn matches(self, s: &ResolveSection) -> bool {
        match self {
            Self::All => true,
            Self::Global => s.link_name.is_none(),
            Self::Links => s.link_name.is_some(),
            Self::WithDns => {
                s.field("Current DNS Server").is_some() || s.field("DNS Servers").is_some()
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ResolvectlState {
    pub sections: Vec<ResolveSection>,
    pub preset: ResolvePreset,
    pub stats_text: String,
    pub selected: usize,
    pub last_error: Option<String>,
    pub loading: bool,
}

impl ResolvectlState {
    pub fn filtered_indices(&self, query: &str) -> Vec<usize> {
        let q = query.trim().to_ascii_lowercase();
        self.sections
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                self.preset.matches(s)
                    && (q.is_empty()
                        || s.title.to_ascii_lowercase().contains(&q)
                        || s.fields.iter().any(|(k, v)| {
                            k.to_ascii_lowercase().contains(&q)
                                || v.to_ascii_lowercase().contains(&q)
                        }))
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn selected_section(&self, query: &str) -> Option<&ResolveSection> {
        let indices = self.filtered_indices(query);
        indices
            .get(self.selected)
            .and_then(|&idx| self.sections.get(idx))
    }

    pub fn clamp_selection(&mut self, query: &str) {
        let len = self.filtered_indices(query).len();
        if len == 0 {
            self.selected = 0;
        } else if self.selected >= len {
            self.selected = len - 1;
        }
    }

    pub fn actions_for_section(&self, section: &ResolveSection) -> Vec<ActionSpec> {
        let mut actions = vec![
            ActionSpec {
                label: "query <domain>".into(),
                description: "Perform a DNS lookup probe via resolvectl query".into(),
                program: "resolvectl".into(),
                args: vec!["query".into(), crate::safety::INPUT_PLACEHOLDER.into()],
                target: "dns-query".into(),
                risk: RiskLevel::Read,
                input: None,
            }
            .with_input(crate::safety::ActionInputSpec {
                prompt: "Domain or IP to query:".into(),
                placeholder: "example.com".into(),
                default_value: String::new(),
                target_from_input: false,
            }),
            ActionSpec {
                label: "flush-caches".into(),
                description: "Flush all local DNS caches".into(),
                program: "resolvectl".into(),
                args: vec!["flush-caches".into()],
                target: "dns-cache".into(),
                risk: RiskLevel::Mutating,
                input: None,
            },
            ActionSpec {
                label: "reset-statistics".into(),
                description: "Reset DNS resolver query statistics".into(),
                program: "resolvectl".into(),
                args: vec!["reset-statistics".into()],
                target: "dns-stats".into(),
                risk: RiskLevel::Mutating,
                input: None,
            },
        ];

        if let Some(link) = &section.link_name {
            actions.push(ActionSpec {
                label: format!("revert {link}"),
                description: "Revert per-link DNS configuration (may disrupt name resolution)".into(),
                program: "resolvectl".into(),
                args: vec!["revert".into(), link.clone()],
                target: link.clone(),
                risk: RiskLevel::Critical,
                input: None,
            });
        }

        actions
    }
}

pub fn fetch(runner: &CommandRunner) -> RefreshResult {
    let status = runner.run_read("resolvectl", &["status"]);
    match status {
        Ok(out) => {
            if !out.success {
                let msg = if out.stderr.trim().is_empty() {
                    format!("resolvectl exited with {:?}", out.exit_code)
                } else {
                    out.stderr.trim().to_string()
                };
                return RefreshResult {
                    module_id: ModuleId::Resolvectl,
                    command_line: out.command_line,
                    elapsed: out.elapsed,
                    payload: Err(msg),
                };
            }
            let sections = parse_resolvectl_status(&out.stdout);
            let stats_text = match runner.run_read("resolvectl", &["statistics"]) {
                Ok(s) if s.success => s.stdout.trim().to_string(),
                Ok(s) => format!("Statistics unavailable: {}", s.stderr.trim()),
                Err(e) => format!("Statistics unavailable: {e}"),
            };
            RefreshResult {
                module_id: ModuleId::Resolvectl,
                command_line: out.command_line,
                elapsed: out.elapsed,
                payload: Ok(ModulePayload::Resolvectl {
                    sections,
                    stats_text,
                }),
            }
        }
        Err(e) => RefreshResult {
            module_id: ModuleId::Resolvectl,
            command_line: "resolvectl status".to_string(),
            elapsed: Duration::from_millis(0),
            payload: Err(e.to_string()),
        },
    }
}

pub fn parse_resolvectl_status(input: &str) -> Vec<ResolveSection> {
    let mut sections: Vec<ResolveSection> = Vec::new();
    let mut current: Option<ResolveSection> = None;

    for raw in input.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            if let Some(sec) = current.take() {
                sections.push(sec);
            }
            continue;
        }

        // Section headers (e.g. "Global", "Link 2 (enp0s3)") have no leading whitespace and no `:`.
        if !raw.starts_with(' ') && !raw.starts_with('\t') && !trimmed.contains(':') {
            if let Some(sec) = current.take() {
                sections.push(sec);
            }
            let link_name = extract_link_name(trimmed);
            current = Some(ResolveSection {
                title: trimmed.to_string(),
                link_name,
                fields: Vec::new(),
            });
            continue;
        }

        if let Some(sec) = current.as_mut() {
            if let Some((k, v)) = trimmed.split_once(':') {
                sec.fields
                    .push((k.trim().to_string(), v.trim().to_string()));
            } else if let Some((_, last_v)) = sec.fields.last_mut() {
                // Continuation line (e.g. multiple DNS servers)
                last_v.push_str(", ");
                last_v.push_str(trimmed);
            }
        }
    }

    if let Some(sec) = current.take() {
        sections.push(sec);
    }

    sections
}

fn extract_link_name(header: &str) -> Option<String> {
    if header.starts_with("Link ")
        && let Some(start) = header.find('(')
        && let Some(end) = header.find(')')
        && end > start + 1
    {
        return Some(header[start + 1..end].to_string());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_global_and_link_sections() {
        let fixture = r#"Global
         Protocols: -LLMNR -mDNS
  resolv.conf mode: foreign
Current DNS Server: 192.168.0.1
       DNS Servers: 192.168.0.1

Link 2 (enp0s3)
    Current Scopes: none
         Protocols: -DefaultRoute
"#;
        let sections = parse_resolvectl_status(fixture);
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].title, "Global");
        assert_eq!(sections[0].field("Current DNS Server"), Some("192.168.0.1"));
        assert_eq!(sections[1].link_name.as_deref(), Some("enp0s3"));
    }
}
