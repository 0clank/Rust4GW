# Rust4GW

Port of the AutoIt program [0clank/BotsHub](https://github.com/0clank/BotsHub) (Guild Wars 1) to Rust. The port is
finished, and the original is not in this repository any more. These rules apply to everyone: the main session and all agents.

- Plan and architecture: `docs/plan.md`
- JSON format of the bots: `docs/bot-format.md`
- JSON rules for using skills: `docs/skill-rules.md`
- What is known about foes, maps, skills and gear: `world/world.db`, SQLite. Ask it with `cargo run -p mcp --release -- sql ".schema"`
- Decisions and their reasons: `docs/decisions.md`. Add every new one there
- What the version numbers mean, and how to simulate with an earlier bot: `docs/versions.md`
- How to open the window without Windows and take pictures of it: `docs/window.md`
- How missions are simulated and played, and how to add one: `docs/missions.md`
- How a whole campaign is simulated, and its data: `docs/campaigns.md`
- Work packages and gates: `docs/orchestrator.md`, state in `docs/STATUS.md`

## Commit every change

- Commit each finished step by itself, right after its checks pass. Never leave changes uncommitted at the end of a turn.
- Stage files by name, only those that belong to the step. Never `git add -A`.
- Message: `<crate or area>: <what changed>`, for example `gw-memory: scan for byte patterns`.
- Everybody works on `main` and pushes there, without branches or pull requests. `git pull --rebase` before each push, and the checks have to pass first.
- Unfinished work that has to stop goes into a commit beginning with `wip:`. It has to build, because the user builds `main`.
- `world/world.db` and `world/ground.db` cannot be merged: only one session changes them at a time.
- Never force a push or rewrite commits that are pushed.

## Porting

- The original is on GitHub, in the version that was ported: [`6d2bd23`](https://github.com/0clank/BotsHub/tree/6d2bd2388df2aa90d4429269bd73f565a3af6933). Paths such as
  `lib/GWA2.au3` in the documents and comments are in there. Clone it outside of this repository if you need it.
- The AutoIt source decides how something behaves. Read the function and what it calls before porting it.
- Port the behaviour, not the lines. Leave out AutoIt workarounds, and say which.
- Never guess offsets, patterns, packet headers or IDs. Take them from the source and name file and function in a comment,
  for example `// GWA2_Assembly.au3: RegisterScanPatterns`.
- Something that looks like a bug in the original: port it as it is, and report it.
- Copy no code from Py4GW or GWCA. Their licences have not been checked.

## Boundaries

- Change only the folders your package owns. If something outside has to change, stop and report it.
- Crates from the bottom up: `gw-core`, `gw-memory`, `gw-data`, `gw-api`, `gw-engine`, `gw-json`, `gw-python`.
  A crate never uses one listed after it. `gw-record` uses only `gw-core` and `gw-data`. `gw-sim` uses only `gw-core`; it is for tests and for
  running the window without the game. `gw-simulate` plays a map of the database in it, and may use all of them but `gw-python`.
- Programs the user starts are in `apps/`, one folder each: `bot` is the window, `mcp` is the MCP server and records runs played by hand. `crates/` holds only what they share.
  An app uses crates, never another app, and a crate never uses an app.
- No memory address outside `gw-memory`. No structure offset outside `gw-memory` and `gw-api`.
- `unsafe` only in `gw-memory`, each use with a `// SAFETY:` comment.
- Bots are JSON or Python, never Rust.

## Never touch the game

Never start Guild Wars, attach to it, or run a program that does. Only the user does that, at the gates. Test with made-up
memory and `gw-sim`. Never report something as working in the game without the user's result.

## Code

- Every wait has a time limit and ends when the user presses stop.
- A command sent to the game may be lost. Check that it took effect, and return an error if not.
- No `unwrap` or `panic` outside tests: a bot must not stop because one value could not be read.
- Add only what the package needs.
- Plain English in names, comments and messages.

## Tests

Test all behaviour that can be tested without the game. A test is worth writing if it would fail because of a mistake someone
could really make.

- Test what the code does, seen from outside: results, errors, commands sent. Not how it does it inside.
- Take expected values from the AutoIt source or work them out by hand. Never copy them from the output of the new code.
- Cover the cases that go wrong in practice: missing values, lost commands, time limits, stop, a wiped party.
- A fixed bug gets a test that failed before the fix.
- Tests give the same result every time and do not really wait: use the clock of `gw-sim`.
- Do not test: plain getters and constructors, derived code, constants against themselves, libraries, or the same case twice.
- Do not write a test only for coverage, and never weaken or remove one to make it pass.
- What only the game can show is not faked with a test. Name it in the report, so that it is checked at the next gate.

## Checks before each commit of code

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p gw-python --features interpreter --all-targets -- -D warnings
cargo test --workspace
cargo test -p gw-python --features interpreter
```

The two for `gw-python` are there because the workspace leaves its program out, which needs Python 3.13. The clippy one is quick and always
runs. The tests take about 4 minutes, and are only needed if `gw-python`, a crate that it uses or a bot in Python has changed.
On Windows set `PYO3_NO_PYTHON=1` for clippy, then it needs no Python.

While working, test only your own crate with `-p <crate>`. Report a check that could not run as not run.
