use crate::modules::{ModuleId, RefreshResult, fetch_kv};
use crate::runner::CommandRunner;
use crate::safety::{ActionInputSpec, ActionSpec, INPUT_PLACEHOLDER, RiskLevel};

pub fn fetch(runner: &CommandRunner) -> RefreshResult {
    fetch_kv(runner, ModuleId::Hostnamectl, "hostnamectl", &["status"])
}

pub fn actions(current_host: &str) -> Vec<ActionSpec> {
    let default_host = current_host.to_string();
    vec![
        ActionSpec {
            label: "status".into(),
            description: "Show full host, OS, kernel, and hardware metadata".into(),
            program: "hostnamectl".into(),
            args: vec!["status".into()],
            target: default_host.clone(),
            risk: RiskLevel::Read,
            input: None,
        },
        ActionSpec {
            label: "set-hostname <name>".into(),
            description: "Change the system static hostname (double confirm required)".into(),
            program: "hostnamectl".into(),
            args: vec!["set-hostname".into(), INPUT_PLACEHOLDER.into()],
            target: "hostname".into(),
            risk: RiskLevel::Critical,
            input: None,
        }
        .with_input(ActionInputSpec {
            prompt: "New static hostname:".into(),
            placeholder: "server-01".into(),
            default_value: default_host,
            target_from_input: true,
        }),
    ]
}
