# Rust4GW: project plan

Written 2026-12-22. What is built so far is in `STATUS.md`.

Ports [0clank/BotsHub](https://github.com/0clank/BotsHub), in version
[`6d2bd23`](https://github.com/0clank/BotsHub/tree/6d2bd2388df2aa90d4429269bd73f565a3af6933). It was a
submodule until everything was ported.

## Goal

Replace the AutoIt version of BotsHub (Guild Wars 1) with a modular program:

- a **Rust core** that talks to the game and does the heavy work: pathing, combat, looting,
- **every bot is a JSON or Python file**, changed and restarted without recompiling,
- a desktop window made with **GPUI**,
- **Python as a module**: the program and all JSON bots work without it.

The AutoIt version stays as it is and keeps working until each replacement is proven.

Not goals:

- Bots written in Rust.
- Porting bots nobody uses any more.
- Running Py4GW scripts unchanged. Their logic can be reused, but names and behaviour differ.
- An in-game overlay or an injected DLL.

## Starting point

The AutoIt code is about 97,000 lines in 135 files:

| Part | Size | Plan |
|---|---|---|
| ID tables: quests, skills, maps, items, mods (`lib/GWA2_ID_*.au3`, `lib/Utils-Items_Modstructs.au3`) | ~14k lines | Convert with a script |
| Memory scan and injected code (`lib/GWA2_Assembly.au3`) | ~4k lines | Rewrite in Rust by hand, first |
| Game functions (`lib/GWA2.au3`) | ~3k lines | Port to Rust as needed |
| Shared behaviour (rest of `lib/`) | varies | Port to Rust as needed, into the engine |
| Window (`lib/BotsHub-GUI.au3`) | ~3k lines | Redesign in GPUI |
| Bots (`src/`) | ~55k lines | JSON or Python, one at a time |

How it reaches the game today, and how the Rust core should start:

1. Open the game process (needs administrator rights).
2. Find addresses by byte patterns, and some by the game's own assertion texts. All are listed in `RegisterScanPatterns`.
3. Allocate memory in the game and write a block of 32-bit x86 code there.
4. Redirect five places in the game to that code: main loop, trader, rendering, map loaded and trade partner.
5. Send commands through a ring buffer of 256-byte slots. The game's own main loop picks them up and runs them.
6. Read the game's state with `ReadProcessMemory`.

A marker, `GWA2RAPI`, records that a client already has the code, so that a restarted hub reuses it.

## Architecture

| Module | Language | Responsibility |
|---|---|---|
| `gw-core` | Rust | Shared interfaces and types: the `Game` trait, IDs, positions, errors, events |
| `gw-memory` | Rust | Attach, pattern scan, code injection, command queue |
| `gw-data` | Rust | Generated ID tables |
| `gw-api` | Rust | Typed functions: player, agents, skills, inventory, map, party, quests, dialogs |
| `gw-engine` | Rust | Pathing, combat, looting, take over, run log |
| `gw-json` | Rust | Reads and plays JSON bots |
| `gw-python` | Rust | Add-on: runs Python bots, using the same API |
| `apps/bot` | Rust | GPUI window: bot list, settings, logs, start and stop |
| `bots` | JSON, Python | All bots |

Rules:

- `gw-core` is at the bottom. No Rust module uses one listed below it.
- Only `gw-memory` knows patterns and injected code. Only `gw-memory` and `gw-api` know structure offsets.
- Every command goes through one queue function. Take over, stop and logging are handled there once.
- Bots never see a memory address.
- The app and `gw-json` work without `gw-python`.
- What several bots need belongs in `gw-engine`, not copied into each bot.

### JSON or Python

**Start with JSON. Use Python only when a bot has to make its own decisions.**

| | JSON | Python |
|---|---|---|
| Good for | Campaign, vanquishes, runs, routes, recordings | Farms with special skill timing, pulling and balling foes, elite missions |
| Describes | What to do, in order | How to decide |
| Needs the add-on | No | Yes |

When many JSON bots need the same missing thing, it becomes a new JSON action. JSON does not get variables, loops or
conditions of its own: a bot that needs them is a Python bot.

Every bot has a JSON file with its name, builds, heroes, consumables and start. It then lists its actions, or names a Python
script. All fields and examples are in `bot-format.md`.

What a script looks like:

```python
def run(gw):
    # builds, heroes and travel are done already, from the JSON file
    gw.move.follow(PATH)
    while gw.agents.foes_in_range(EARSHOT) >= 7:
        keep_enchantments_up(gw)
        spike(gw)
    gw.loot.pick_up()
```

### Python as an add-on

- `gw-python` is a separate program that ships with its own Python runtime, so the user installs nothing.
- The app looks for it at startup. Without it, Python bots are shown as unavailable and everything else works.
- The app starts it for one game client and one script, and exchanges start, stop, take over and log messages with it.
- It is built on the same `gw-api` and `gw-engine`, so no game function is written twice.
- A crash in a script does not take the app down.

### Proposed folders

```text
Rust4GW/
  Cargo.toml
  apps/            programs the user starts
    bot/           the window
    mcp/           MCP server for an AI, records runs played by hand
  crates/          what the apps share
    gw-core/
    gw-memory/
    gw-data/
    gw-api/
    gw-engine/
    gw-json/
    gw-python/
    gw-record/     recordings of runs, and the skill file
    gw-sim/        simulated game, for tests and the window
    gw-simulate/   plays a map of the database in it, for `mcp simulate`
  bots/
    campaign/      JSON
    titles/        JSON or Python, also the seven fixed vanquishes
    runs/          JSON or Python
    farms/         JSON or Python
    missions/      mostly Python
  tools/           the numbers of the skills for gw-sim, the simulation for the browser, the map viewer, the build editor with the container for both, and the release
  docs/
```

Bots are sorted by what they do, not by language. A Python bot is a JSON file with its script next to it.

## Decisions

All decisions, also those made since, are in `decisions.md`.

| Topic | Choice | Reason |
|---|---|---|
| Core | Rust | Compiler checks where mistakes crash the game |
| Bots | JSON first, Python for own logic | No recompiling, easy to share and change |
| Python binding | PyO3, in a separate program | The app must not need Python |
| Existing campaign files | Keep the format working | The 29 EotN steps carry over |
| Window | GPUI | Asked for by the user. Replaces egui |
| Game access | From outside the game process | As today. A crash in a bot or the window usually leaves the game running |
| Injected code | Built with an assembler library such as `iced-x86` | Replaces the homemade assembler |
| Several game clients | One bot worker per client | A stuck bot must not stop the others |

Working from outside means that what is read can be slightly out of date, and that a command takes effect a moment later.
Functions therefore wait for the result and report a timeout instead of assuming success.

## Phases

Each phase ends with a check in the game. Do not start the next one before it passes.

### Phase 1: prototype

- [ ] Create the Rust workspace
- [ ] Find the game clients, attach, and show the character name
- [ ] Port only the patterns needed here
- [ ] Read the player, nearby agents, and the current map
- [ ] Refuse a client that the AutoIt version has already modified, and use a different marker
- [ ] Inject the main loop hook and the command queue
- [ ] Commands: move, change target, use skill
- [ ] Use all of this from a small Rust test program

**Done when** the test program lists nearby agents with values matching the AutoIt version, walks to a point and uses a skill,
and the game stays stable for 30 minutes, including map changes and a restart of the program.

**Stop and reconsider if** the game keeps crashing for reasons that cannot be explained.

### Phase 2: first JSON bot, a fixed vanquish

The first bot is Mount Qinkai (`src/vanquishes/LuxonMountQinkai.au3`). It is the shortest of the seven fixed vanquishes, takes
about 20 minutes, and has one blessing and a list of 45 points. It walks straight from point to point, so no pathing is needed
yet. The user sets up the party and builds, as today.

- [ ] Convert the ID tables
- [ ] Read the phase 2 part of `bot-format.md`, and report mistakes in a file with the action and the reason
- [ ] Travel to an outpost, switch to hard mode, enter the map, and detect a party wipe
- [ ] Go to an NPC, send dialogs, and take the faction blessing
- [ ] Move to a point while fighting: choose targets, use skills 1 to 8, chase foes that run away
- [ ] Get unstuck, let heroes revive the player, and give up after a time limit
- [ ] Read whether the area is vanquished
- [ ] Convert the list of points from the AutoIt file with a script
- [ ] Minimal window: choose client and bot, start, stop, log

Left for phase 3: loot, chests, consets, summoning stones, and handing in faction points. For the comparison, switch these
off in the AutoIt version where possible.

**Done when** it vanquishes the map in hard mode 10 times in a row unattended, with a success rate and run time close to the
AutoIt version. Test single stretches of the route, then a full run in normal mode, before the first hard mode run.

### Phase 3: shared systems

- [ ] The other six fixed vanquishes as JSON. Asuran, Norn and Vanguard take several blessings on the way
- [ ] Pathing on the walkable area of the map
- [ ] Player builds, heroes, hero behaviour, and party teams for 4, 6 and 8 players (`conf/teams.json`, format in `lib/Utils-Party.au3`)
- [ ] Looting, chests, inventory, storage, selling, salvage and loot settings
- [ ] Consets, summoning stones, and handing in faction points
- [ ] Take over: the user plays while the bot waits
- [ ] Run log with every dialog offered and sent
- [ ] Campaign steps from the existing files, with progress for each character

**Done when** several EotN steps in a row play from the existing files.

### Phase 4: Python module

- [ ] Program that runs one script on one game client
- [ ] Expose the API and engine functions that already exist
- [ ] Start, stop, take over and log messages between it and the app
- [ ] Port one farm with its own logic. Suggested: `src/farms/Minotaurs.au3`, one of the shortest at 108 lines
- [ ] Short description of the functions

**Done when** the farm finishes 20 runs in a row close to the AutoIt version, and the app and all JSON bots still work with the
module removed.

### Phase 5: remaining bots and full window

- [ ] List the bots still in use, most used first, and mark each as JSON or Python
- [ ] Port them one at a time, each compared with its AutoIt version
- [ ] Action Recorder, saving JSON bots
- [ ] Complete the window: settings, teams, campaign progress, theme
- [ ] Package the program, with and without the Python module

**Done when** nothing you use still needs AutoIt.

Bots not yet proven in AutoIt come last. Otherwise a bug could be old or come from the port, with no way to tell.

## Testing

- **Without the game:** pattern scanning on saved memory, structure sizes and offsets, generated tables compared with the
  AutoIt files, every JSON bot checked for mistakes, and engine decisions on a simulated game.
- **With the game:** the check at the end of each phase, done by hand. This will be the slowest part of the project.
- Never run the AutoIt and Rust versions on the same client at once: both redirect the same places in the game.

## Risks

| Risk | Answer |
|---|---|
| A mistake in injected code crashes the game | Few commands at first, each tested alone |
| A game patch moves addresses | Patterns in one place, and a startup report naming those not found |
| Upstream fixes no longer merge | Watch 0clank/BotsHub and phiwi/BotsHub after each game patch, and port what matters by hand |
| JSON slowly turns into a programming language | No variables, loops or conditions: such a bot is written in Python |
| Mistakes in Python bots only show while running | Check scripts at startup, and ship type hints for the API |
| Python reacts too slowly for tight skill timing | Move that piece into `gw-engine` and call it from Python |
| A shared Python bot does harm | A script can do anything the user can: only run scripts from people you trust |
| The API grows without a plan | Add a function only when a bot needs it |
| The port stalls halfway | AutoIt keeps working, and finished bots stay usable |
| Automation breaks the game's rules | Same account risk as today; the port does not reduce it |

## Open questions

- Which bots are really used? This decides the size of phase 5.
- Should several clients run at once from the first version?
- Will others use it?

## Licence

BotsHub is under Apache 2.0. Keep the licence and `CREDITS.md`, as the port derives from that work. Check the licence of
Py4GW before copying any of its code.
