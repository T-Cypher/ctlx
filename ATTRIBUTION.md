# Attribution & Build Environment

## AI Assistant Attribution

This project (`ctlx`) was designed, scaffolded, implemented, tested, and documented in an interactive pair-programming session with:

- **Assistant:** **Antigravity**
- **Organization:** Google DeepMind
- **Model Family:** Gemini large language model (running inside the Google Antigravity platform)
- **Human Role:** Defined project vision, language/framework choice (Rust + Ratatui), safety model requirements (Read-Only default, 1×/2× confirmation, dry-run, privilege elevation prompt), theming selections, history/revert behavior, filter presets, and interactive verification feedback.
- **Agent Role:** Mapped the architecture, wrote all Rust modules, TUI views, modals, parsers, unit tests, documentation, CI workflow, and release packaging; verified every change with `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `cargo build --release`.

## Circumstances & Build Environment

Recorded directly from the remote development VM where `ctlx v0.1.0` was built and verified on **December 31, 2026**:

| Property | Value |
| --- | --- |
| **Operating System** | Ubuntu 24.04.5 LTS |
| **Kernel** | `Linux 6.18.65 #1-DevBox SMP PREEMPT_DYNAMIC x86_64` |
| **Virtualization** | KVM / Cloud Hypervisor (`devbox`) |
| **CPU** | 4 × `Intel(R) Xeon(R) CPU @ 2.30GHz` (`x86_64`) |
| **Memory** | 15 GiB RAM (8.0 GiB swap) |
| **Rust Compiler** | `rustc 1.100.0 (0ef1bc386 2026-11-09)` |
| **Cargo** | `cargo 1.100.0 (3acc79c0c 2026-11-05)` |
| **Rust Edition** | `2024` |

### `*ctl` Tools Present During Development
- **Available on VM:** `systemctl`, `journalctl`, `resolvectl`, `loginctl`, `hostnamectl`, `timedatectl`, `networkctl`, `localectl`, `udevadm`
- **Absent on VM (used to verify auto-discovery & graceful degradation):** `bootctl`, `coredumpctl`

### Build & Verification Summary
- **Unit tests:** `19 passed, 0 failed` (`cargo test`)
- **Linter:** `cargo clippy --all-targets -- -D warnings` — `0 warnings, 0 errors`
- **Release binary:** `x86_64` GNU/Linux ELF 64-bit PIE (`~1.9 MB` stripped, dynamically linked only to `libc.so.6` and `libgcc_s.so.1`)

## Color Palette Credits

The built-in palettes in `src/ui/theme.rs` are inspired by these wonderful community color schemes:
- [Catppuccin](https://catppuccin.com) — Mocha (Mauve accent), Macchiato, Frappé, and Latte
- [Tokyo Night](https://github.com/folke/tokyonight.nvim)
- [Dracula](https://draculatheme.com)
- [Gruvbox](https://github.com/morhetz/gruvbox)
- [Nord](https://www.nordtheme.com)
- [One Dark](https://github.com/atom/one-dark-syntax)
