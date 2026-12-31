use crate::ui::theme::ThemeId;
use clap::Parser;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafetyMode {
    /// Default safe mode: only RiskLevel::Read actions execute.
    ReadOnly,
    /// Interactive write mode: Mutating actions require 1x confirm; Critical require 2x confirm.
    AllowWrite,
}

impl SafetyMode {
    pub fn label(self) -> &'static str {
        match self {
            SafetyMode::ReadOnly => "READ-ONLY",
            SafetyMode::AllowWrite => "WRITE",
        }
    }

    pub fn is_read_only(self) -> bool {
        matches!(self, SafetyMode::ReadOnly)
    }
}

#[derive(Debug, Parser)]
#[command(
    name = "ctlx",
    version,
    about = "Unified, safety-first interactive TUI for Linux *ctl utilities"
)]
pub struct Cli {
    /// Launch in strict read-only dashboard mode (default)
    #[arg(long, default_value_t = true, conflicts_with = "allow_write")]
    pub read_only: bool,

    /// Enable mutating and critical actions behind single/double confirmation prompts
    #[arg(long, default_value_t = false)]
    pub allow_write: bool,

    /// Log confirmed commands instead of executing them (great for testing confirmations)
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,

    /// Initial module to open (systemctl, journalctl, resolvectl, loginctl, hostnamectl, timedatectl, networkctl, localectl, coredumpctl, bootctl)
    #[arg(long, short)]
    pub module: Option<String>,

    /// Color theme (default, tokyo-night, dracula, gruvbox-dark, nord, one-dark, catppuccin-mocha, catppuccin-macchiato, catppuccin-frappe, catppuccin-latte)
    #[arg(long, short, default_value = "default")]
    pub theme: String,
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub safety_mode: SafetyMode,
    pub dry_run: bool,
    pub initial_module: Option<String>,
    pub theme_id: ThemeId,
}

impl From<Cli> for AppConfig {
    fn from(cli: Cli) -> Self {
        let safety_mode = if cli.allow_write {
            SafetyMode::AllowWrite
        } else {
            SafetyMode::ReadOnly
        };
        let theme_id = ThemeId::from_name(&cli.theme).unwrap_or_default();
        Self {
            safety_mode,
            dry_run: cli.dry_run,
            initial_module: cli.module,
            theme_id,
        }
    }
}
