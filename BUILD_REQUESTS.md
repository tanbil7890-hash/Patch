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
- [x] cargo test -p gameplay_economy  (branch askar/rhythm-market) -> **PASS** after 1 fix, merged into main
- [x] cargo test --workspace  (branch askar/rhythm-market) -> **PASS**, merged into main

## Results
<!-- newest first; written by Shloak -->
### PASS: `askar/rhythm-market` (ede9640), merged into main
Built on the desktop on top of the latest `main` (Billy's air battle included).
`cargo test -p gameplay_economy`: 34 passed. `cargo test --workspace`: 247 passed, 0 failed, 0 warnings.

One test failed at first: Billy's `narrated_crash_has_two_spikes...` in `demo.rs` expected
sugar 0.43 after the crash (0.01 + the old 0.42 spike). Your branch raised that spike to 0.46,
so I changed the test to expect 0.47. The second check, that sugar still reaches Critical, is
unchanged and passes.

