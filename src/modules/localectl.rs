use crate::modules::{ModuleId, RefreshResult, fetch_kv};
use crate::runner::CommandRunner;
use crate::safety::{ActionInputSpec, ActionSpec, INPUT_PLACEHOLDER, RiskLevel};

pub fn fetch(runner: &CommandRunner) -> RefreshResult {
    fetch_kv(runner, ModuleId::Localectl, "localectl", &["status"])
}

pub fn actions() -> Vec<ActionSpec> {
    vec![
        ActionSpec {
            label: "list-locales".into(),
            description: "List installed system locales".into(),
            program: "localectl".into(),
            args: vec!["list-locales".into(), "--no-pager".into()],
            target: "locale".into(),
            risk: RiskLevel::Read,
            input: None,
        },
        ActionSpec {
            label: "set-locale <locale>".into(),
            description: "Set default system locale (double confirm required)".into(),
            program: "localectl".into(),
            args: vec!["set-locale".into(), INPUT_PLACEHOLDER.into()],
            target: "locale".into(),
            risk: RiskLevel::Critical,
            input: None,
        }
        .with_input(ActionInputSpec {
            prompt: "Locale assignment (e.g. LANG=C.UTF-8):".into(),
            placeholder: "LANG=C.UTF-8".into(),
            default_value: "LANG=C.UTF-8".into(),
            target_from_input: true,
        }),
    ]
}
