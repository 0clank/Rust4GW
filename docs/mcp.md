# MCP server

Lets an AI, such as Claude on the user's PC, look at recorded runs, write and check bots, and plan builds. It works with files
only and never touches the game. The game does not have to run.

## Connect it

Build it once with `cargo build -p mcp --release`. Then, for Claude Code, with the folder of Rust4GW:

```powershell
claude mcp add rust4gw -- cmd /c C:\path\to\Rust4GW\tools\mcp.cmd
```

This starts a copy of the newest build, so that a new one can be built while Claude is open. A chat that is open keeps the build it
started with, and a new chat gets the newest. Without the repository, for example from the zip, name the program and the folder:
`claude mcp add rust4gw -- C:\path\to\Rust4GW\mcp.exe serve C:\path\to\Rust4GW`.

The folder holds `bots`, `data` and `logs`. Save the skills and record runs in the same folder: see `recordings.md`.

## Tools

| Tool | What it does |
|---|---|
| `find_skills` | Skills by name, profession, attribute or elite, with costs, times and values at the ranks 0 and 15 |
| `read_build`, `write_build` | Template codes. A build that the game would not take is refused with the reason |
| `find_names` | Names of maps, heroes, items, quests and foes, as bots use them |
| `list_bots`, `read_bot`, `check_bot` | The bots with their scripts, and mistakes in a JSON |
| `save_bot` | Saves a bot in `bots/ai`. All others are never changed |
| `read_guide` | `bot-format.md`, `python.md` and the functions for scripts |
| `list_runs`, `run_overview` | Recordings: result, maps, each fight, deaths, skills used |
| `run_detail` | A few seconds: skills, deaths, health, energy, distances |
| `compare_runs` | A table of several runs |
| `world_facts` | What all runs together tell about a map, a foe or an NPC, from the database `world/world.db`. Also what a skill does and what a piece of gear gives |
| `world_sql` | Any other question to that database, in SQL. It can only change something if that was asked for |

No answer is longer than 12,000 letters, about 3000 tokens.

## Commands about maps

`mcp way FROM TO` shows the exits from one map to another, the same way that `walk_to` of a bot plans. `mcp ways ROUTES` prints the way around
the walls on each map of our bots, for the pictures of the website. `mcp arrivals GW_DAT MAP`
shows the points at which the player can come into a map, from the `Gw.dat` on this PC. It saves nothing, and does not work while
the game runs, because the game keeps the file for itself.

## What to know

- A script in `bots/ai` cannot import files next to the original, such as `realm.py`. **It can do anything on the computer that the
  user can do**, so read it before you start it. Mistakes in it only show when it runs.
- Descriptions of skills are only there for those that the window has loaded from the wiki.
- What the numbers of a skill mean, such as damage or healing, is not in the data of the game.
- One run says little, because foes move differently each time. Compare several.
