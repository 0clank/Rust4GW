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

Decisions are in `decisions.md`.

On Linux, building needs `libxkbcommon-dev` and `libxkbcommon-x11-dev`. With `gcc-mingw-w64-x86-64`,
`cargo check --target x86_64-pc-windows-gnu -p rust4gw -p gw-memory` checks the Windows code too.

## Found in the original

Ported as it is, unless noted.

- `UseSkillEx` (`Utils.au3`) looks for the energy cost in `Unknown4`, which no longer holds it: the check never stops a skill.
- `GetAgentArray` (`GWA2.au3`) lets agents of type 0 through every type filter, and without a type returns only those. `Game::agents`
  returns all kinds and leaves the choice to the caller.
- `GetAreaVanquished` (`GWA2.au3`) also says yes when the number of foes cannot be read. Here that is an error.
- `GetHeroCount` (`GWA2.au3`) counts the heroes of other players too.

## Open questions

See the end of `plan.md`.
