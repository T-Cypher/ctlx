# Changelog

All notable changes to `ctlx` are documented in this file.

## [0.1.0] - 2026-12-31

### Added
- **Modular `*ctl` architecture** with runtime `PATH` auto-discovery and graceful degradation for missing binaries.
- **10 supported `*ctl` modules:** `systemctl`, `journalctl`, `resolvectl`, `loginctl`, `hostnamectl`, `timedatectl`, `networkctl`, `localectl`, `coredumpctl`, and `bootctl`.
- **Three-tier safety model:**
  - Read-Only default mode (`--read-only`).
  - `--dry-run` mode to safely test input and confirmation prompts without executing mutations.
  - `--allow-write` mode with **1× confirmation** for `MUTATING` actions and **2× confirmation** (warning + exact target typing) for `CRITICAL` actions.
  - Automatic critical escalation for protected system units (`ssh`, `sshd`, `systemd-journald`, `dbus`, `systemd-resolved`, `NetworkManager`, etc.).
- **Interactive input prompts** (`ActionInputSpec`) with live command preview and empty-input validation (`resolvectl query`, `hostnamectl set-hostname`, `timedatectl set-timezone`, `localectl set-locale`, `journalctl --vacuum-time`).
- **Privilege-error detection & interactive `sudo` elevation prompt** that suspends and restores the TUI cleanly around `sudo`.
- **Change history & revert system (`H`)** storing the last 10 commands in `$XDG_CONFIG_HOME/ctlx/history.json` with live-value comparison before restoring.
- **Filter presets (`f`)** across `systemctl` (`all`, `enabled`, `disabled`, `masked`, `active`, `failed`, `services`, `timers`, `sockets`), `journalctl`, `resolvectl`, `networkctl`, and `loginctl`.
- **10 built-in color themes (`t` / `--theme`)** with live preview: Default, Tokyo Night, Dracula, Gruvbox Dark, Nord, One Dark, and all 4 Catppuccin flavors (Mocha/Mauve, Macchiato, Frappé, Latte).
- **19 unit tests**, strict zero-warning Clippy checks, and GitHub Actions CI workflow.
