use crate::modules::{ModuleId, RefreshResult, fetch_kv};
use crate::runner::CommandRunner;
use crate::safety::{ActionSpec, RiskLevel};

pub fn fetch(runner: &CommandRunner) -> RefreshResult {
    fetch_kv(runner, ModuleId::Bootctl, "bootctl", &["status", "--no-pager"])
}

pub fn actions() -> Vec<ActionSpec> {
    vec![
        ActionSpec {
            label: "status".into(),
            description: "Show EFI and bootloader status".into(),
            program: "bootctl".into(),
            args: vec!["status".into(), "--no-pager".into()],
            target: "bootloader".into(),
            risk: RiskLevel::Read,
            input: None,
        },
        ActionSpec {
            label: "update".into(),
            description: "Update installed systemd-boot binary (double confirm)".into(),
            program: "bootctl".into(),
            args: vec!["update".into()],
            target: "systemd-boot".into(),
            risk: RiskLevel::Critical,
            input: None,
        },
    ]
}
