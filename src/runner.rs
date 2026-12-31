use anyhow::{Context, Result};
use std::env;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct CommandOutput {
    pub command_line: String,
    pub stdout: String,
    pub stderr: String,
    pub success: bool,
    pub exit_code: Option<i32>,
    pub elapsed: Duration,
}

#[derive(Debug, Clone, Default)]
pub struct CommandRunner {
    pub dry_run: bool,
}

impl CommandRunner {
    pub fn new(dry_run: bool) -> Self {
        Self { dry_run }
    }

    pub fn format_cmd(program: &str, args: &[String]) -> String {
        let mut parts = Vec::with_capacity(args.len() + 1);
        parts.push(shell_escape(program));
        for a in args {
            parts.push(shell_escape(a));
        }
        parts.join(" ")
    }

    pub fn is_binary_available(name: &str) -> bool {
        if let Some(paths) = env::var_os("PATH") {
            for dir in env::split_paths(&paths) {
                let candidate = dir.join(name);
                if is_executable(&candidate) {
                    return true;
                }
            }
        }
        false
    }

    /// Execute a read-only inspection command (always runs even in dry-run mode).
    pub fn run_read(&self, program: &str, args: &[&str]) -> Result<CommandOutput> {
        let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        self.execute(program, &owned)
    }

    /// Execute a state-changing command (respects dry_run flag).
    pub fn run_action(&self, program: &str, args: &[String]) -> Result<CommandOutput> {
        let command_line = Self::format_cmd(program, args);
        if self.dry_run {
            return Ok(CommandOutput {
                command_line: command_line.clone(),
                stdout: format!("[DRY-RUN] Would execute: {command_line}"),
                stderr: String::new(),
                success: true,
                exit_code: Some(0),
                elapsed: Duration::from_millis(0),
            });
        }
        self.execute(program, args)
    }

    fn execute(&self, program: &str, args: &[String]) -> Result<CommandOutput> {
        let command_line = Self::format_cmd(program, args);
        let start = Instant::now();
        let output = Command::new(program)
            .args(args)
            .output()
            .with_context(|| format!("failed to spawn `{program}`"))?;
        let elapsed = start.elapsed();
        Ok(CommandOutput {
            command_line,
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            success: output.status.success(),
            exit_code: output.status.code(),
            elapsed,
        })
    }
}

fn is_executable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = path.metadata() {
            return meta.permissions().mode() & 0o111 != 0;
        }
    }
    true
}

fn shell_escape(s: &str) -> String {
    if s.is_empty() {
        return "''".to_string();
    }
    if s.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | ':' | '=' | '@' | '+'))
    {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\"'\"'"))
    }
}

/// Detect common Linux/systemd/polkit permission & authentication failures.
pub fn is_privilege_error(output: &CommandOutput) -> bool {
    if output.success {
        return false;
    }
    let combined = format!("{}\n{}", output.stderr, output.stdout).to_ascii_lowercase();
    const PATTERNS: &[&str] = &[
        "permission denied",
        "access denied",
        "interactive authentication required",
        "operation not permitted",
        "not permitted",
        "must be root",
        "authorization failed",
        "failed to authenticate",
        "insufficient permissions",
    ];
    PATTERNS.iter().any(|p| combined.contains(p))
}

/// Zero-subprocess check for effective UID 0 on Linux via /proc/self/status.
pub fn is_running_as_root() -> bool {
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("Uid:") {
                let mut parts = rest.split_whitespace();
                let _real = parts.next();
                if let Some(effective) = parts.next() {
                    return effective == "0";
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_output(success: bool, stderr: &str) -> CommandOutput {
        CommandOutput {
            command_line: "test".into(),
            stdout: String::new(),
            stderr: stderr.into(),
            success,
            exit_code: if success { Some(0) } else { Some(1) },
            elapsed: Duration::from_millis(1),
        }
    }

    #[test]
    fn detects_common_privilege_errors() {
        assert!(is_privilege_error(&sample_output(
            false,
            "Failed to reset statistics: Permission denied"
        )));
        assert!(is_privilege_error(&sample_output(
            false,
            "Interactive authentication required."
        )));
        assert!(is_privilege_error(&sample_output(
            false,
            "Access denied"
        )));
        assert!(is_privilege_error(&sample_output(
            false,
            "Operation not permitted"
        )));
        assert!(!is_privilege_error(&sample_output(
            false,
            "Unit does-not-exist.service not found."
        )));
        assert!(!is_privilege_error(&sample_output(
            true,
            "Permission denied"
        )));
    }
}
