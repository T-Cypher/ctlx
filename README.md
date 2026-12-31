# `ctlx`

**A unified, safety-first interactive Rust TUI for Linux `*ctl` utilities.**

Manage `systemctl`, `journalctl`, `resolvectl`, `loginctl`, `hostnamectl`, `timedatectl`, `networkctl`, `localectl`, `coredumpctl`, and `bootctl` from a single keyboard-driven terminal dashboard—with **Read-Only mode by default**, **1×/2× confirmation prompts**, **live-checked revert history**, **filter presets**, **interactive `sudo` elevation**, and **10 color themes**.

![Rust](https://img.shields.io/badge/Rust-2024%20edition-orange?logo=rust)
![License](https://img.shields.io/badge/License-MIT-blue)
![Tests](https://img.shields.io/badge/tests-19%20passing-brightgreen)
![Built%20with](https://img.shields.io/badge/built%20with-Antigravity%20%28Google%20DeepMind%29-8839ef)

---

## Features

- **10 modular `*ctl` views with auto-discovery**
  - Detects installed binaries on `PATH` and degrades gracefully when a tool is missing (`bootctl`, `coredumpctl`, etc.) or inactive (`systemd-networkd`, `systemctl --user` without a bus).
  - Structured JSON/NDJSON parsing (`systemctl`, `journalctl`) with plain-text fallbacks.
  - Persistent bottom **command preview bar** showing the exact underlying command and execution time.
- **Three-tier safety model**
  - **Read-Only (default):** only `READ` commands execute; mutations are blocked with a command preview.
  - **Dry-Run (`--dry-run`):** walk through interactive prompts and confirmation dialogs without touching the system.
  - **Write (`--allow-write`):** `MUTATING` actions require **1× confirmation**; `CRITICAL` actions (and protected units like `sshd`, `systemd-journald`, `dbus`, `systemd-resolved`, `NetworkManager`) require **2× confirmation** with exact target typing.
- **Interactive input prompts**
  - Parameterized commands (`resolvectl query`, `hostnamectl set-hostname`, `timedatectl set-timezone`, `localectl set-locale`, `journalctl --vacuum-time`) prompt for input with live command preview before entering the safety gate.
- **Privilege-error detection & `sudo` elevation**
  - Detects `Permission denied`, `Access denied`, `Interactive authentication required`, and similar errors, then offers to re-run with `sudo` by cleanly suspending and restoring the TUI.
- **Change history & revert (`H`)**
  - Stores the last **10** mutating/critical commands in `$XDG_CONFIG_HOME/ctlx/history.json` (fallback `~/.config/ctlx/history.json`).
  - Checks the **current live value** before reverting—if it already matches the previous value, it reports `No Revert Needed`; if it differs, it routes the restore command through the safety gate.
- **Filter presets (`f`)**
  - `systemctl`: `all`, `enabled`, `disabled`, `masked`, `active`, `failed`, `services`, `timers`, `sockets`
  - `journalctl`: `all`, `errors`, `warnings+`, `systemd`, `kernel`
  - `resolvectl`: `all`, `global`, `links`, `with-dns`
  - `networkctl`: `all`, `routable`, `configured`, `unmanaged`, `ether`
  - `loginctl`: `all`, `with-seat`, `tty`
- **10 built-in color themes (`t` or `--theme <name>`)**
  - Live preview as you scroll with `j`/`k` (`Enter` applies, `Esc` reverts):
  - **Classic & Popular:** `default`, `tokyo-night`, `dracula`, `gruvbox-dark`, `nord`, `one-dark`
  - **Catppuccin:** `catppuccin-mocha` *(alias: `mauve`)*, `catppuccin-macchiato`, `catppuccin-frappe`, `catppuccin-latte` *(light)*

---

## Supported Modules

| Key | Module | Primary View | Notable Actions |
| --- | --- | --- | --- |
| `1` | `systemctl` | Units (`UNIT`, `LOAD`, `ACTIVE`, `SUB`) + `show` detail | `status`, `start`, `restart`, `reload`, `enable`, `stop`, `disable`, `mask` |
| `2` | `journalctl` | Live journal entries (newest first) with PID & priority colors | `disk-usage`, `rotate`, `vacuum-time <age>`, `vacuum-size 500M` |
| `3` | `resolvectl` | Global & per-link DNS sections + statistics | `query <domain>`, `flush-caches`, `reset-statistics`, `revert <link>` |
| `4` | `loginctl` | Active login sessions | `show-session`, `lock-session`, `terminate-session`, `kill-user` |
| `5` | `hostnamectl` | Host, OS, kernel, virtualization & firmware properties | `status`, `set-hostname <name>` |
| `6` | `timedatectl` | Clock, timezone, NTP & RTC status | `timesync-status`, `set-ntp true/false`, `set-timezone <tz>` |
| `7` | `networkctl` | Network links & operational/setup states | `status`, `renew`, `reconfigure`, `down` |
| `8` | `localectl` | System locale & keymap properties | `list-locales`, `set-locale <locale>` |
| `9` | `coredumpctl` | Crash dump list (auto-degrades when absent) | `info` |
| `0` | `bootctl` | EFI & bootloader status (auto-degrades when absent) | `status`, `update` |

---

## Installation & Usage

### Build from source
```bash
git clone https://github.com/T-Cypher/ctlx.git
cd ctlx
cargo build --release
./target/release/ctlx
```

### Common invocations
```bash
ctlx                              # Safe read-only dashboard (default)
ctlx --dry-run                    # Test input, 1x/2x confirm & history safely
ctlx --allow-write                # Enable live mutating/critical actions
ctlx -m systemctl                 # Open directly on systemctl
ctlx --theme catppuccin-mocha     # Launch with a specific color palette
```

---

## Keybindings

| Key | Action |
| --- | --- |
| `1`–`9`, `0` / `Tab` / `Shift+Tab` | Switch between discovered `*ctl` modules |
| `j`/`k` or `↑`/`↓`, `g`/`G`, `PgUp`/`PgDn` | Navigate lists |
| `/` | Live filter/search (`Esc` clears) |
| `f` | Cycle module filter preset |
| `r` | Refresh current module |
| `a` | Open actions menu (shows risk tier & command preview) |
| `H` | Open change history & revert modal (last 10 changes) |
| `t` | Open live color theme picker |
| `s` | Toggle `--system` / `--user` scope (`systemctl`) |
| `l` | Jump from selected unit to filtered logs (`systemctl` → `journalctl`) |
| `p` / `u` / `[` `]` | Priority filter, clear unit filter, boot offset (`journalctl`) |
| `?` | Help overlay |
| `q` / `Ctrl+C` | Quit cleanly (restores terminal state) |

---

## Project Structure

```text
ctlx/
├── .github/workflows/ci.yml   # CI: cargo test, clippy -D warnings, release build
├── src/
│   ├── main.rs                # CLI entry, panic-safe terminal lifecycle, sudo handoff
│   ├── config.rs              # CLI flags (--read-only, --allow-write, --dry-run, --module, --theme)
│   ├── app.rs                 # App state, background workers, modal routing, history/revert
│   ├── runner.rs              # Subprocess execution, PATH discovery, privilege-error detection
│   ├── safety.rs              # RiskLevel, ActionSpec, ActionInputSpec, 1x/2x confirm state machine
│   ├── history.rs             # Last-10 history store & live-value revert comparison
│   ├── modules/               # systemctl, journalctl, resolvectl, loginctl, hostnamectl,
│   │                          # timedatectl, networkctl, localectl, coredumpctl, bootctl
│   └── ui/
│       ├── mod.rs             # Main layout, responsive tab bar, module views
│       ├── modal.rs           # Help, ActionMenu, Input, Confirm, Elevate, History, ThemePicker
│       └── theme.rs           # 10 color palettes & semantic styles
├── ATTRIBUTION.md             # AI attribution, model info & exact VM build environment
├── CHANGELOG.md               # Release notes
├── CONTRIBUTING.md            # Development & module extension guide
├── COPYRIGHT.md               # Copyright & third-party crate notice
├── LICENSE                    # MIT License
└── POLICY.md                  # Security, safety, privilege escalation & privacy policy
```

---

## Attribution & Build Environment

This project was collaboratively designed, implemented, tested, and documented with **Antigravity** (agentic AI coding assistant by **Google DeepMind**, powered by a Gemini large language model).

Built and verified on **December 31, 2026** in an `x86_64` Ubuntu 24.04.5 LTS KVM VM (`Linux 6.18.65`, 4 × `Intel(R) Xeon(R) CPU @ 2.30GHz`, 15 GiB RAM) using `rustc 1.100.0` / `cargo 1.100.0`.

For full attribution details and circumstances, see [ATTRIBUTION.md](./ATTRIBUTION.md).

---

## Documentation

- [ATTRIBUTION.md](./ATTRIBUTION.md) — AI authorship, model details, and hardware/toolchain environment
- [COPYRIGHT.md](./COPYRIGHT.md) — Copyright notice and third-party dependencies
- [POLICY.md](./POLICY.md) — Safety tiers, privilege escalation, privacy, and security reporting
- [CONTRIBUTING.md](./CONTRIBUTING.md) — How to build, test, and add new `*ctl` modules
- [CHANGELOG.md](./CHANGELOG.md) — Version history
- [LICENSE](./LICENSE) — MIT License
