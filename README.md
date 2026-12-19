# Galactose Galore
Roslyn Hackathon — 100% Rust / Bevy 0.20 rhythm action-RPG.

See [PROJECT_PLAN.md](PROJECT_PLAN.md) for rules, roles and sync workflow.

```
cargo check --workspace
cargo run -p game
```

Heavy assets live in `assets/` and are tracked with Git LFS (`git lfs install` first).

## Play

Run `cargo run --release -p game` and pick a mode.

| Key | Mode |
| --- | --- |
| Enter | Play or continue three deliveries with market stops and rhythm duels |
| A | Lead two escorts against six Glaze interceptors |
| O | Explore the valley and collect eight landmark stamps in any order |
| F | Practice the nine-ring courier course |
| B | Play the five-chapter branching story |
| D | Watch the seven-scene tour. Press A to launch an air battle |

Start directly with `cargo run --release -p game -- --battle` or `cargo run --release -p game -- --demo`.

See the [flight and campaign controls](tools/valley/Controls.md) and the [playtests and packaging guide](tools/valley/README.md).

Deadline: **3:30 PM EST (absolute latest)**. Everything must be deeply tested. See section 8 of the plan.
- **Push immediately:** commit and push after every change, no asking (see AGENTS.md).
