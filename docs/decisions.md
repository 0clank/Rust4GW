# Decisions

Every decision made for the port, newest last. A new decision gets the next number. One that is replaced stays, with a note
what replaced it. **By** says who decided: the user, the plan (`plan.md`, written with the user), or Claude while building.
Decisions by Claude can be changed by the user at any time.

## From the plan, 2026-12-22

| No. | Decision | Reason | By |
|---|---|---|---|
| 1 | The core and the window are written in Rust | The compiler checks where mistakes crash the game | Plan |
| 2 | Every bot is a JSON file with either `actions` or a Python `script`, never Rust | Changed and shared without recompiling | Plan |
| 3 | JSON first. Python only for bots that make their own decisions | Simpler to check and to show in the window | Plan |
| 4 | JSON has no variables, loops or conditions | It would slowly become a programming language | Plan |
| 5 | Python is an add-on: a separate program made with PyO3, with its own runtime | The app and all JSON bots must work without it | Plan |
| 6 | The window uses egui | The alternative at that time, wgui, was only beginning | Plan. **Replaced by 24** |
| 7 | The game is reached from outside its process, no DLL | As today. A crash in a bot usually leaves the game running | Plan |
| 8 | Injected code is built with `iced-x86` | Replaces the homemade assembler | Plan |
| 9 | One bot worker per game client | A stuck bot must not stop the others | Plan |
| 10 | The existing campaign files and `conf/teams.json` stay readable | The 29 EotN steps and personal teams carry over | Plan |
| 11 | The AutoIt code is not changed. It is a submodule fixed to one version | It keeps working until each replacement is proven | Plan |
| 12 | The first bot is the vanquish of Mount Qinkai | The shortest fixed vanquish, and needs no pathing | Plan |
| 13 | AutoIt and Rust never modify the same client. A client with the marker `GWA2RAPI` is refused | Both redirect the same places in the game | Plan |
| 14 | No code from Py4GW or GWCA | Their licences have not been checked | Plan |

## While building

| No. | Date | Decision | Reason | By |
|---|---|---|---|---|
| 15 | 2026-12-22 | The port is collected on the branch `claude/project-thread-74b1p5`, not on `main`. Agents start from there | The session may only write to this branch | Claude |
| 16 | 2026-12-22 | Bots never use `Game` directly but a `Session` around it | Stop, take over, waiting and messages are handled in one place | Claude |
| 17 | 2026-12-22 | All commands are one enum, `Command`, sent through `Session::send`. It has only what phase 2 needs | One way to the game. It grows with the bots | Claude |
| 18 | 2026-12-22 | A command after a take over on another map ends in `Error::Interrupted`. The original leaves out the command and goes on | The bot would walk to points of the wrong map | Claude |
| 19 | 2026-12-22 | A value that cannot be read is an error, never 0 | In the original, an unreadable count of foes looks like a finished vanquish | Claude |
| 20 | 2026-12-22 | `gw-memory` has a shared trait `Memory`, with made-up memory for tests | B1, B2 and `gw-api` need the same one | Claude |
| 21 | 2026-12-22 | `tools` is part of the workspace | The checks cover it | Claude |
| 22 | 2026-12-22 | Lints forbid `unsafe` outside `gw-memory`, and `unwrap`, `expect` and `panic` outside tests | The compiler enforces the rules of `CLAUDE.md` | Claude |
| 23 | 2026-12-22 | The main session may start Guild Wars on the user's PC and inject the port into it if needed. Agents still never touch the game | The user allowed it | User |
| 24 | 2026-12-22 | The window uses [GPUI](https://gpui.rs/) instead of egui, version 0.3 with `gpui_platform` | Asked for by the user | User |
| 25 | 2026-12-22 | No extra widget library for GPUI for now | The first window needs only lists, buttons and a log | Claude |
| 26 | 2026-12-22 | The workspace needs Rust 1.100 or newer | GPUI follows the latest stable Rust and did not build with 1.97 | Claude |
| 27 | 2026-12-22 | Every decision is written down in this file | Asked for by the user | User |
| 28 | 2026-12-22 | The interfaces of `gw-core` stand, and B1, B3 and B5 are the first packages | They need no game and lead to the first game test and to the fighting code | User |
