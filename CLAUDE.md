# Cellwell

A spreadsheet whose interface is agg-gui and whose engine is GridCraft's, used unmodified. It
exists to make agg-gui stronger. Read [docs/PLAN.md](docs/PLAN.md) before starting work: it says
what is shared, what is ours, the order of work and the rules.

- **Not interface: use GridCraft's crates.** Never copy, fork or rewrite what they do.
- **Interface: ours, on agg-gui.** Never port GridCraft's egui code. What agg-gui lacks is added
  to agg-gui.
- To make a command reachable, add it to `cellwell-core/src/commands/table.rs`, and its dialog, if
  it needs one, to `forms_data.rs`. Menus, shortcuts, dialogs and coverage follow from those.
- Then `UPDATE_COVERAGE=1 cargo test --release` rewrites `docs/COVERAGE.md`.
- Before a push: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test --release`, and `cargo check -p cellwell-core --target wasm32-unknown-unknown`, from
  a checkout outside `rust-apps`. Inside it, `.cargo/config.toml` swaps in the local agg-gui, which
  can hide that a clone no longer builds; it also changes `Cargo.lock`, which is not committed.
- Look at a change in the real window too:
  `CELLWELL_SCREENSHOT=out.png cargo run --release -- --sample sales`.
