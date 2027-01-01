# Rust4GW

Try out Guild Wars 1 teams without the game. Rust4GW simulates whole vanquishes in hard mode, with the foes, maps, skills and gear of the
real game, and shows what every member of the team did.

**[Build editor](https://build.shape-box.com/)** · **[Map viewer](https://build.shape-box.com/maps/)**, both in the browser, with nothing
to install.

![A simulated vanquish of Jaya Bluffs: the way of the party over the map, where each foe died, and a replay](docs/images/simulation.png)

| Part | What it does |
|---|---|
| **Simulation** | Plays a team of up to eight through a map in hard mode, fight by fight |
| **Build editor** | Puts a team together, with skills, runes, weapons and food, and sends it into the simulation |
| **Map viewer** | Shows the maps with their foes, patrols, NPCs, quests and exits |
| **World database** | What is known about foes, maps, NPCs, quests, skills and gear, in one SQLite file |
| **Bots** | Play the real game on Windows, and record what happens there |
| **MCP server** | Lets an AI such as Claude ask the database, read recordings, and write bots and builds |

They belong together. The bots record real fights, the recordings fill the database, the simulation plays by the database and is
compared with the recordings, and the build editor shows the result.

## Simulation

The simulated party walks over the real ground of a map and meets the groups that were recorded there. Costs, recharge times, ranges,
armor, conditions, hexes, spirits, minions, line of sight, death penalty and resurrection shrines follow the rules of the
[Guild Wars Wiki](https://wiki.guildwars.com). Where the wiki has no answer, such as whom foes attack, they come from recordings or are
estimates. The party is played by the same code that plays the real game.

- **Maps:** the 31 with foes recorded in hard mode, 30 of them in Cantha and one in the Far Shiverpeaks. Each further recording can
  add one.
- **How close it is:** on 26 December 2026 the simulation matched 23 recordings to 87% on average, in seconds in fights, damage, and
  health lost by the party, its spirits and its minions. Simulated runs match each other to 89%, because luck makes each one different.
- **What that does not say:** many rules were adjusted to these recordings. Ferndale was simulated before that was done for it, and
  reached 85%.

Without the build editor, a team that was recorded often plays:

```bash
cargo run -p mcp --release -- simulate "Jaya Bluffs" --runs 4
```

[docs/recordings.md](docs/recordings.md#simulated-vanquishes) explains the options.

## Website

One website with an address for each tool, made for the own computer and for a server: [tools/website](tools/website/README.md). To run it on
your own computer, double-click `tools/website/start.cmd` on Windows.

### Build editor

It has all 1,330 skills that a player can use outside of PvP, template codes of the game, insignias, runes, weapon sets, pets,
consumables, and builds from the [PvX wiki](https://gwpvx.fandom.com) to begin with. After a simulation it shows the replay on the
map, damage, healing, energy, uptimes, skill rotations, and the last seconds before each death.

### Map viewer

![Sunqua Vale in the map viewer: walkable ground, groups of foes with their patrols, NPCs, quests, shrines and exits](docs/images/map-viewer.png)

It shows single maps and whole continents, flat or in 3D. A click on an NPC tells what it sells, collects or teaches, and which quests
it has. Groups of foes are only there on maps that somebody has recorded.
More is in its [README](tools/website/src/map-viewer/README.md).

## Bots

> **Bots are [against the rules of Guild Wars](https://wiki.guildwars.com/wiki/Bot), and ArenaNet
> [closes accounts](https://wiki.guildwars.com/wiki/Account_Blocks_and_Violations) that use them.** The simulation, the build editor and
> the map viewer never touch the game.

The window `rust4gw.exe` finds the running game, lists the bots, and starts, stops and records them. Each bot is a JSON file, with a
Python script if it has to make its own decisions.

| Tried in the game | |
|---|---|
| Auto Vanquish, Auto Vanquish and Explore | Kill all foes of the map where the player stands. Whole maps in hard mode |
| Record Outposts | Visits towns and outposts and records their NPCs |
| Mantids | Farm in Wajjun Bazaar |
| Ferndale | Vanquish with a fixed way, once |

**Most of the others have never been tried in the game**: farms, chest runs, elite areas, titles and the campaign of Eye of the North.
[docs/STATUS.md](docs/STATUS.md) has the details.

## Build it

You need [Rust](https://rustup.rs) 1.100 or newer, and [Node.js](https://nodejs.org) 22 for the two pages. There is no finished download yet.

```bash
git clone https://github.com/0clank/Rust4GW.git
cd Rust4GW
cargo build --release -p mcp    # simulation, database and MCP server
cargo build --release -p bot    # the window for the bots
```

The programs are then in `target/release`. Bots with a Python script need one more program: see
[docs/python.md](docs/python.md#building-the-program). The window can also be tried without Guild Wars, on a small simulated game of its own.

If it says that another version has modified the client, restart Guild Wars.

## Folders

| Folder | Holds |
|---|---|
| `apps` | The programs: `bot` is the window, `mcp` has the commands for the simulation and the database, and the MCP server |
| `crates` | What the programs share. `gw-sim` is the simulated game, `gw-simulate` plays a map of the database in it, `gw-memory` the only part that reaches into the real one |
| `tools` | Build editor, map viewer, and scripts for releases |
| `world` | The databases: `world.db` for facts, `ground.db` for the ground of all maps, `props.db` for walls and rocks |
| `bots`, `skills` | The bots, and the rules by which they use skills |
| `docs` | Everything below |

## Documents

| To learn about | Read |
|---|---|
| Recordings, the database and simulated vanquishes | [recordings.md](docs/recordings.md) |
| Connecting an AI | [mcp.md](docs/mcp.md) |
| Running the two pages on a server | [hosting.md](docs/hosting.md) |
| Writing a bot | [bot-format.md](docs/bot-format.md), [targeting.md](docs/targeting.md), [python.md](docs/python.md), [skill-rules.md](docs/skill-rules.md), and [an example with every field](docs/bot-example.json) |
| Which bots there are | [bots.md](docs/bots.md) |
| Versions and releases | [versions.md](docs/versions.md), [release.md](docs/release.md) |
| Why something is the way it is | [decisions.md](docs/decisions.md) |
| The port that this began with | [plan.md](docs/plan.md), [orchestrator.md](docs/orchestrator.md) |

## Where it comes from

Rust4GW began in December 2026 as a port of [BotsHub](https://github.com/0clank/BotsHub), a collection of bots by caustic-kronos and
others, written in AutoIt. Most bots and the access to the game still come from there. The simulation, the build editor, the map viewer
and the database are new.

## Licence

[Apache 2.0](LICENSE), like BotsHub. Some parts come from others under licences of their own: [NOTICE.md](NOTICE.md) names them and their
authors.

This is a project by fans. Guild Wars belongs to ArenaNet, which has nothing to do with it.
