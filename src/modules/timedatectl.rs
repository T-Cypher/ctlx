use crate::modules::{ModuleId, RefreshResult, fetch_kv};
use crate::runner::CommandRunner;
use crate::safety::{ActionInputSpec, ActionSpec, INPUT_PLACEHOLDER, RiskLevel};

pub fn fetch(runner: &CommandRunner) -> RefreshResult {
    fetch_kv(runner, ModuleId::Timedatectl, "timedatectl", &["status"])
}

pub fn actions() -> Vec<ActionSpec> {
    vec![
        ActionSpec {
            label: "timesync-status".into(),
            description: "Show NTP synchronization details".into(),
            program: "timedatectl".into(),
            args: vec!["timesync-status".into()],
            target: "clock".into(),
            risk: RiskLevel::Read,
            input: None,
        },
        ActionSpec {
            label: "set-ntp true".into(),
            description: "Enable automatic NTP clock synchronization".into(),
            program: "timedatectl".into(),
            args: vec!["set-ntp".into(), "true".into()],
            target: "ntp".into(),
            risk: RiskLevel::Mutating,
            input: None,
        },
        ActionSpec {
            label: "set-ntp false".into(),
            description: "Disable automatic NTP clock synchronization".into(),
            program: "timedatectl".into(),
            args: vec!["set-ntp".into(), "false".into()],
            target: "ntp".into(),
            risk: RiskLevel::Critical,
            input: None,
        },
        ActionSpec {
            label: "set-timezone <tz>".into(),
            description: "Change the system timezone (double confirm required)".into(),
            program: "timedatectl".into(),
            args: vec!["set-timezone".into(), INPUT_PLACEHOLDER.into()],
            target: "timezone".into(),
            risk: RiskLevel::Critical,
            input: None,
        }
        .with_input(ActionInputSpec {
            prompt: "Timezone identifier:".into(),
            placeholder: "Europe/Lisbon or UTC".into(),
            default_value: "UTC".into(),
            target_from_input: true,
        }),
    ]
}
