# Contributing to `ctlx`

Contributions are welcome! `ctlx` is intentionally modular and small so adding a new `*ctl` tool or improving an existing one is straightforward.

## Development Workflow

```bash
# Run all unit tests
cargo test

# Lint strictly (must pass with zero warnings)
cargo clippy --all-targets -- -D warnings

# Run safely in read-only or dry-run mode
cargo run
cargo run -- --dry-run -m systemctl

# Build optimized release binary
cargo build --release
```

## Adding a New `*ctl` Module

1. Create `src/modules/<tool>.rs` with:
   - A `fetch(&CommandRunner) -> RefreshResult` function (use `fetch_kv` for simple `Key: Value` tools).
   - A pure parser function with at least one `#[cfg(test)]` fixture test.
   - Declared `ActionSpec` items with accurate `RiskLevel` (`Read`, `Mutating`, or `Critical`).
2. Register the new `ModuleId` variant in `src/modules/mod.rs` (`ALL`, `from_name`, `display_name`, `short_label`).
3. Wire state, background fetch, and action menu into `src/app.rs`.
4. Add a table/detail view (or reuse `render_kv_view`) in `src/ui/mod.rs`.
5. If an action takes user input, attach `ActionInputSpec` instead of hardcoding values.
6. If an action modifies reversible state, add a `StateCheck` / `RevertPlan` entry in `src/history.rs`.

## Safety Guidelines for Pull Requests

- Never bypass `evaluate_gate()` for mutating or critical commands.
- Always show the exact command preview before confirmation.
- Verify `cargo test` and `cargo clippy --all-targets -- -D warnings` pass cleanly.
