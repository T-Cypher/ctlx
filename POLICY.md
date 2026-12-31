# Security, Safety & Usage Policy

## 1. Safety-First Execution Model

`ctlx` wraps real Linux system management utilities (`systemctl`, `journalctl`, `resolvectl`, `loginctl`, `hostnamectl`, `timedatectl`, `networkctl`, `localectl`, `coredumpctl`, and `bootctl`). Because misuse of these commands can disrupt services, networking, or boot configuration, `ctlx` enforces a strict three-tier safety policy:

| Mode / Tier | Flag | Behavior |
| --- | --- | --- |
| **Read-Only** *(default)* | *(none)* or `--read-only` | Only `READ` inspection commands execute. All mutating and critical actions are blocked with a command preview. |
| **Dry-Run** | `--dry-run` | Unlocks interactive input prompts and confirmation modals for safe testing without spawning state-changing commands. |
| **Write Mode** | `--allow-write` | Enables `MUTATING` actions behind **1× confirmation** and `CRITICAL` actions behind **2× confirmation** (warning dialog + exact target name typing). |

### Protected System Units
Any mutating action targeting critical units—including `ssh.service`, `sshd.service`, `systemd-journald`, `systemd-resolved`, `systemd-networkd`, `systemd-logind`, `systemd-udevd`, `dbus`, and `NetworkManager.service`—is automatically escalated to **`CRITICAL` (2× confirmation)**.

## 2. Privilege Escalation Policy

- `ctlx` does **not** store, log, cache, or transmit passwords.
- When run as a non-root user and a command fails with a permission/polkit error (`Permission denied`, `Access denied`, `Interactive authentication required`, etc.), `ctlx` presents an explicit **Elevated Privileges Required** prompt showing the exact `sudo <command>` preview.
- Only if the user approves (`y`/`Enter`) does `ctlx` temporarily suspend the TUI and invoke the system's standard `sudo` binary with inherited TTY I/O.
- `ctlx` never attempts to elevate automatically when already running as root (checked via `/proc/self/status`).

## 3. Data Privacy & Local Storage

- `ctlx` makes **no network requests** and sends **no telemetry**.
- Local change history (up to the last 10 actions) is stored locally at:
  - `$XDG_CONFIG_HOME/ctlx/history.json` (or `~/.config/ctlx/history.json`).
- History entries contain timestamps, module names, executed command previews, and before/after state values for revert checks. Delete that file at any time to clear local history.

## 4. Responsible Use & Disclaimer

- Use `--dry-run` first when testing on unfamiliar machines.
- This software is provided **"AS IS"**, without warranty of any kind (see [LICENSE](./LICENSE)). You are responsible for reviewing command previews before confirming any state-changing operation on a production system.

## 5. Reporting Security Issues

If you discover a bug that could bypass a confirmation gate, misclassify a critical action, or mishandle command escaping/elevation, please open a private security advisory (or issue if non-sensitive) on the repository with reproduction steps and your `ctlx --version` / OS details.
