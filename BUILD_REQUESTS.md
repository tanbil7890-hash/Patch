# Build requests (remote compiling for weak laptops)

Askar's laptop can't build Bevy fast, so builds run on Shloak's **desktop**
(Ryzen 5500, 12 threads, all dependencies already compiled). You never
compile locally: you write what you need here, push, and the build bot
answers in this same file.

## How to ask for a build (do this EVERY time you need something compiled)

1. `git pull --rebase --autostash origin main`
2. Push your code changes first (the bot builds whatever is on `main`).
3. Add one line per command under **Requests**, exactly like this:
   ```
   - [ ] cargo test -p gameplay_economy
   ```
4. Commit and push this file.
5. Within about a minute the bot pulls, builds on the desktop, and pushes
   back. The line becomes `- [x] ... -> PASS` or `-> FAIL`, and the last
   lines of output appear under **Results**. Pull to read them.

### What to request (pick the smallest one that answers your question)
| You changed | Request |
|---|---|
| Anything, quick "does it compile?" | `cargo check --workspace` |
| `gameplay_economy` logic | `cargo test -p gameplay_economy` |
| Anything in `shared_core` (affects every crate!) | `cargo test --workspace` |
| Before merging into `main` / before the demo | `cargo test --workspace` **and** `cargo build -p game --release` |

Allowed: `cargo check`, `cargo test`, `cargo build`, `cargo clippy`, with
plain arguments only (letters, digits, `-_./=:`). Anything else is
rejected (the bot runs on Shloak's machine and will not run shell code).

Prefer direct access? `scripts/remote-build.sh desktop test -p gameplay_economy`
does the same thing interactively, once Shloak has given you SSH access.

## Requests
<!-- add "- [ ] cargo ..." lines below this comment -->

## Results
<!-- newest first; written by the build bot -->
