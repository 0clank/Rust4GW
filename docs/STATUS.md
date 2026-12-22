# Status

Kept up to date by the orchestrator. Packages are described in `orchestrator.md`.

| Package | State | Branch | Waits for |
|---|---|---|---|
| A1 Workspace | merged | `claude/project-thread-74b1p5` | |
| A2 Shared interfaces | merged | `claude/project-thread-74b1p5` | |
| B1 Pattern scanner | waiting | | the user's go |
| B2 Injected code and queue | waiting | | the user's go |
| B3 ID tables | waiting | | the user's go |
| B4 JSON bots: reading | waiting | | the user's go |
| B5 Simulated game | waiting | | the user's go |
| B6 Window | waiting | | B5, and B4 for the bot list |
| C1 Attach and read | waiting | | B1 |
| C2 Hook and first commands | waiting | | B2, gate 1 |
| D1 Travel, NPCs, vanquish state | waiting | | gate 2, B3, B5 |
| D2 Moving and fighting | waiting | | A2, B5 |
| D3 Mount Qinkai | waiting | | B4, D1, D2 |

## Gates

| Gate | State | Result |
|---|---|---|
| 1 Reading | not tested | |
| 2 First commands | not tested | |
| 3 First vanquish | not tested | |

## Decisions since the start

- `main` is as the user left it. The port is collected on `claude/project-thread-74b1p5`, and agents start from there.
- A bot never uses `Game` directly but a `Session`, which wraps it. Stop, take over, waiting and messages are handled there once.
- All commands are one enum, `Command`, and go through `Session::send`. It has only what phase 2 needs and grows with the bots.
- After a take over on a changed map, the original leaves out one command and goes on. Here the bot gets `Error::Interrupted`,
  so that it does not keep walking to points of another map.
- `gw-memory` also has a shared trait, `Memory`, with made-up memory in `fake` for tests. B1, B2 and `gw-api` use it.
- `tools` is part of the workspace, so that the checks cover it.
- The lints of the workspace forbid `unsafe` outside `gw-memory`, and `unwrap`, `expect` and `panic` outside tests.
- `cargo check --target x86_64-pc-windows-gnu -p gw-memory` checks the Windows code of `gw-memory` on Linux.
- 2026-12-22, from the user: the main session may start Guild Wars on their PC and inject the port into it if needed. This
  replaces "Never touch the game" for the main session at the gates. Agents still never touch the game.

## Found in the original

Ported as it is, unless noted.

- `UseSkillEx` (`Utils.au3`) looks for the energy cost in `Unknown4`, which no longer holds it: the check never stops a skill.
- `GetAgentArray` (`GWA2.au3`) lets agents of type 0 through every type filter, and without a type returns only those. `Game::agents`
  returns all kinds and leaves the choice to the caller.
- `GetAreaVanquished` (`GWA2.au3`) also says yes when the number of foes cannot be read. Here that is an error.
- `GetHeroCount` (`GWA2.au3`) counts the heroes of other players too.

## Open questions

See the end of `plan.md`.
