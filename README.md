# Sweets and Treats (working title)
Roslyn Hackathon — 100% Rust / Bevy 0.20 rhythm action-RPG.

See [PROJECT_PLAN.md](PROJECT_PLAN.md) for rules, roles and sync workflow.

```
cargo check --workspace
cargo run -p game
```

Heavy assets live in `assets/` and are tracked with Git LFS (`git lfs install` first).

## Modes
- Full game: `cargo run -p game --release`
- Demo mode (quick guided slice for the live pitch): `cargo run -p game --release -- --demo`

Deadline: **3:30 PM EST (absolute latest)**. Everything must be deeply tested. See section 8 of the plan.
- **Push immediately:** commit and push after every change, no asking (see AGENTS.md).
