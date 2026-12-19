# Build requests (remote compiling for weak laptops)

Askar's laptop can't build Bevy fast, so **Shloak compiles for you** on his
desktop (Ryzen 5500, 12 threads, all dependencies already compiled). You
write what you need compiled here, push, and tell Shloak. Shloak compiles
it and writes the result back into this file.

## How to ask for a build (do this EVERY time you need something compiled)

1. `git pull --rebase --autostash origin main`
2. Push your code changes first (Shloak compiles whatever is on `main`, or the branch you name).
3. Add one line per command under **Requests**, exactly like this:
   ```
   - [ ] cargo test -p gameplay_economy
   ```
4. Commit and push this file.
5. Tell Shloak (team chat). Shloak pulls, compiles it on the desktop, and
   pushes back: the line becomes `- [x] ... -> PASS` or `-> FAIL`, and the
   errors / last lines of output appear under **Results**. Pull to read them.
6. Add a short note after the command if it helps, e.g.
   `- [ ] cargo test -p gameplay_economy  (changed market.rs, want the soak test)`.
   Work on a branch? Name it: `- [ ] cargo test --workspace  (branch askar/foo)`.

### What to request (pick the smallest one that answers your question)
| You changed | Request |
|---|---|
| Anything, quick "does it compile?" | `cargo check --workspace` |
| `gameplay_economy` logic | `cargo test -p gameplay_economy` |
| Anything in `shared_core` (affects every crate!) | `cargo test --workspace` |
| Before merging into `main` / before the demo | `cargo test --workspace` **and** `cargo build -p game --release` |

Stick to `cargo check`, `cargo test`, `cargo build`, `cargo clippy` with plain
arguments: Shloak runs exactly what you write on his own machine.

Prefer direct access? `scripts/remote-build.sh desktop test -p gameplay_economy`
does the same thing interactively, once Shloak has given you SSH access.

## Requests
<!-- add "- [ ] cargo ..." lines below this comment -->
- [ ] cargo test -p gameplay_economy  (branch askar/rhythm-market — GlazeWave cue, ExitDemoRequested guard, sugar relief floor, 5 new headless edge-case tests)
- [ ] cargo test --workspace  (branch askar/rhythm-market — verify all crate tests pass before merging to main)

## Results
<!-- newest first; written by Shloak -->
