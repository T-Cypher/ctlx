use crate::config::SafetyMode;
use crate::runner::CommandRunner;
use serde::{Deserialize, Serialize};

/// Risk classification for every action exposed by a *ctl module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiskLevel {
    /// Non-mutating inspection commands; always allowed.
    Read,
    /// State-changing commands; require 1x confirmation when write mode is enabled.
    Mutating,
    /// System-critical commands; require 2x confirmation (warning + exact target match).
    Critical,
}

impl RiskLevel {
    pub fn badge(self) -> &'static str {
        match self {
            RiskLevel::Read => "READ",
            RiskLevel::Mutating => "MUTATING",
            RiskLevel::Critical => "CRITICAL",
        }
    }
}

/// Optional interactive text input prompt attached to an ActionSpec.
#[derive(Debug, Clone)]
pub struct ActionInputSpec {
    pub prompt: String,
    pub placeholder: String,
    pub default_value: String,
    /// When true, the resolved `target` (used for 2x confirmation) becomes the entered value.
    pub target_from_input: bool,
}

/// Complete specification of a single action on a module item.
#[derive(Debug, Clone)]
pub struct ActionSpec {
    pub label: String,
    pub description: String,
    pub program: String,
    pub args: Vec<String>,
    /// Target identifier the user must type during step 2 of a critical confirmation.
    pub target: String,
    pub risk: RiskLevel,
    /// If present, the user is prompted for input before the safety gate evaluates the action.
    pub input: Option<ActionInputSpec>,
}

pub const INPUT_PLACEHOLDER: &str = "{INPUT}";

impl ActionSpec {
    pub fn with_input(mut self, spec: ActionInputSpec) -> Self {
        self.input = Some(spec);
        self
    }

    pub fn preview_command(&self) -> String {
        CommandRunner::format_cmd(&self.program, &self.args)
    }

    pub fn preview_with_input(&self, value: &str) -> String {
        let trimmed = value.trim();
        let replacement = if trimmed.is_empty() {
            INPUT_PLACEHOLDER
        } else {
            trimmed
        };
        let resolved: Vec<String> = self
            .args
            .iter()
            .map(|a| a.replace(INPUT_PLACEHOLDER, replacement))
            .collect();
        CommandRunner::format_cmd(&self.program, &resolved)
    }

    /// Substitute user input into args (and optionally target), clearing `input`.
    pub fn resolve_input(&self, value: &str) -> Option<ActionSpec> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return None;
        }
        let target_from_input = self
            .input
            .as_ref()
            .map(|i| i.target_from_input)
            .unwrap_or(false);
        let args = self
            .args
            .iter()
            .map(|a| a.replace(INPUT_PLACEHOLDER, trimmed))
            .collect();
        let label = self.label.replace(INPUT_PLACEHOLDER, trimmed);
        let target = if target_from_input {
            trimmed.to_string()
        } else {
            self.target.clone()
        };
        Some(ActionSpec {
            label,
            description: self.description.clone(),
            program: self.program.clone(),
            args,
            target,
            risk: self.risk,
            input: None,
        })
    }
}

/// Known systemd units where *any* mutating action should be escalated to Critical (2x confirm).
pub const CRITICAL_UNIT_PREFIXES: &[&str] = &[
    "ssh.service",
    "sshd.service",
    "systemd-journald",
    "systemd-resolved",
    "systemd-networkd",
    "systemd-logind",
    "systemd-udevd",
    "dbus.service",
    "dbus.socket",
    "dbus-broker",
    "NetworkManager.service",
    "systemd-initctl",
];

pub fn is_critical_unit(unit: &str) -> bool {
    CRITICAL_UNIT_PREFIXES
        .iter()
        .any(|prefix| unit == *prefix || unit.starts_with(prefix))
}

/// Decision returned by the safety gate when an action is requested.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateDecision {
    /// Allowed to execute immediately (RiskLevel::Read).
    ExecuteNow,
    /// Blocked because ReadOnly mode is active and --dry-run is not set.
    BlockedReadOnly { reason: String },
    /// Requires a single confirmation prompt.
    RequireSingleConfirm,
    /// Requires a two-step confirmation (warning acknowledgment + typed target).
    RequireDoubleConfirm,
}

pub fn evaluate_gate(action: &ActionSpec, mode: SafetyMode, dry_run: bool) -> GateDecision {
    if action.risk == RiskLevel::Read {
        return GateDecision::ExecuteNow;
    }
    // Allow walking through the confirmation prompts in --dry-run even while in ReadOnly mode
    // so users can safely test the single- and double-confirmation UX.
    if mode.is_read_only() && !dry_run {
        return GateDecision::BlockedReadOnly {
            reason: format!(
                "Blocked in READ-ONLY mode ({}). Relaunch with --dry-run to test prompts or --allow-write to execute.",
                action.risk.badge()
            ),
        };
    }
    match action.risk {
        RiskLevel::Read => GateDecision::ExecuteNow,
        RiskLevel::Mutating => GateDecision::RequireSingleConfirm,
        RiskLevel::Critical => GateDecision::RequireDoubleConfirm,
    }
}

/// State machine driving single- and double-confirmation modals.
#[derive(Debug, Clone)]
pub enum ConfirmationState {
    Single {
        action: ActionSpec,
    },
    DoubleStep1 {
        action: ActionSpec,
    },
    DoubleStep2 {
        action: ActionSpec,
        typed: String,
        mismatch: bool,
    },
}

#[derive(Debug, Clone)]
pub enum ConfirmOutcome {
    Pending,
    Cancelled,
    Approved(Box<ActionSpec>),
}

impl ConfirmationState {
    pub fn from_action(action: ActionSpec, decision: &GateDecision) -> Option<Self> {
        match decision {
            GateDecision::RequireSingleConfirm => Some(Self::Single { action }),
            GateDecision::RequireDoubleConfirm => Some(Self::DoubleStep1 { action }),
            GateDecision::ExecuteNow | GateDecision::BlockedReadOnly { .. } => None,
        }
    }

    pub fn confirm_or_advance(&mut self) -> ConfirmOutcome {
        match self {
            Self::Single { action } => ConfirmOutcome::Approved(Box::new(action.clone())),
            Self::DoubleStep1 { action } => {
                let next = action.clone();
                *self = Self::DoubleStep2 {
                    action: next,
                    typed: String::new(),
                    mismatch: false,
                };
                ConfirmOutcome::Pending
            }
            Self::DoubleStep2 {
                action,
                typed,
                mismatch,
            } => {
                if typed.trim() == action.target {
                    ConfirmOutcome::Approved(Box::new(action.clone()))
                } else {
                    *mismatch = true;
                    ConfirmOutcome::Pending
                }
            }
        }
    }

    pub fn cancel(&self) -> ConfirmOutcome {
        ConfirmOutcome::Cancelled
    }

    pub fn push_char(&mut self, c: char) {
        if let Self::DoubleStep2 {
            typed, mismatch, ..
        } = self
        {
            typed.push(c);
            *mismatch = false;
        }
    }

    pub fn pop_char(&mut self) {
        if let Self::DoubleStep2 {
            typed, mismatch, ..
        } = self
        {
            typed.pop();
            *mismatch = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(risk: RiskLevel, target: &str) -> ActionSpec {
        ActionSpec {
            label: "test".into(),
            description: "desc".into(),
            program: "systemctl".into(),
            args: vec!["restart".into(), target.into()],
            target: target.into(),
            risk,
            input: None,
        }
    }

    #[test]
    fn resolves_interactive_input_and_updates_target() {
        let spec = ActionSpec {
            label: "set-hostname".into(),
            description: "Change hostname".into(),
            program: "hostnamectl".into(),
            args: vec!["set-hostname".into(), INPUT_PLACEHOLDER.into()],
            target: "hostname".into(),
            risk: RiskLevel::Critical,
            input: None,
        }
        .with_input(ActionInputSpec {
            prompt: "New hostname:".into(),
            placeholder: "my-server".into(),
            default_value: String::new(),
            target_from_input: true,
        });

        assert!(spec.resolve_input("   ").is_none());
        let resolved = spec.resolve_input("prod-01").unwrap();
        assert!(resolved.input.is_none());
        assert_eq!(resolved.args, vec!["set-hostname", "prod-01"]);
        assert_eq!(resolved.target, "prod-01");
        assert_eq!(resolved.risk, RiskLevel::Critical);
    }

    #[test]
    fn readonly_allows_read_and_blocks_mutations() {
        assert_eq!(
            evaluate_gate(&sample(RiskLevel::Read, "cron.service"), SafetyMode::ReadOnly, false),
            GateDecision::ExecuteNow
        );
        assert!(matches!(
            evaluate_gate(&sample(RiskLevel::Mutating, "cron.service"), SafetyMode::ReadOnly, false),
            GateDecision::BlockedReadOnly { .. }
        ));
        assert!(matches!(
            evaluate_gate(&sample(RiskLevel::Critical, "ssh.service"), SafetyMode::ReadOnly, false),
            GateDecision::BlockedReadOnly { .. }
        ));
    }

    #[test]
    fn dry_run_allows_testing_confirmation_flows_from_readonly() {
        assert_eq!(
            evaluate_gate(&sample(RiskLevel::Mutating, "cron.service"), SafetyMode::ReadOnly, true),
            GateDecision::RequireSingleConfirm
        );
        assert_eq!(
            evaluate_gate(&sample(RiskLevel::Critical, "ssh.service"), SafetyMode::ReadOnly, true),
            GateDecision::RequireDoubleConfirm
        );
    }

    #[test]
    fn double_confirm_requires_exact_target_match() {
        let action = sample(RiskLevel::Critical, "ssh.service");
        let mut state =
            ConfirmationState::from_action(action, &GateDecision::RequireDoubleConfirm).unwrap();

        // Step 1 advances to Step 2
        assert!(matches!(state.confirm_or_advance(), ConfirmOutcome::Pending));
        assert!(matches!(state, ConfirmationState::DoubleStep2 { .. }));

        // Wrong target does not approve
        for c in "wrong.service".chars() {
            state.push_char(c);
        }
        assert!(matches!(state.confirm_or_advance(), ConfirmOutcome::Pending));
        assert!(matches!(
            state,
            ConfirmationState::DoubleStep2 { mismatch: true, .. }
        ));

        // Clear and type exact target
        for _ in 0..20 {
            state.pop_char();
        }
        for c in "ssh.service".chars() {
            state.push_char(c);
        }
        assert!(matches!(
            state.confirm_or_advance(),
            ConfirmOutcome::Approved(_)
        ));
    }

    #[test]
    fn critical_unit_detection() {
        assert!(is_critical_unit("ssh.service"));
        assert!(is_critical_unit("sshd.service"));
        assert!(is_critical_unit("systemd-journald.service"));
        assert!(is_critical_unit("dbus.service"));
        assert!(!is_critical_unit("cron.service"));
    }
}
