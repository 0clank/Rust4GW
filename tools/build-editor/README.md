# Build editor

A page to put a team for Guild Wars together, the player and up to seven heroes, and to let it play in the simulation.

- **Skills**: all 1,330 that one can put on a bar outside of PvP, with search, filters, drag and drop, and template codes of the game.
- **Attributes and gear**: insignias, runes, headgear, weapons with prefix, suffix and inscription. The page adds up ranks, health, energy
  and armor, and shows where each point comes from.
- **Food and buffs**: consumables, blessings, summoning stones and the ranks of titles.
- **Simulation**: the team clears one of the maps of the database in hard mode, once or up to 20 times. The statistics show how it ended and
  why, the way over the map with a replay, and what each member, each skill and each kind of foe did in each fight.
- **Presets**: single builds to put on one member, and full teams, from the [PvX wiki](https://gwpvx.fandom.com). Each links its page. On
  the own computer there are also some teams that fail, to try the simulation.
- **Open** has the teams that were saved in this browser.

## Start it

Double-click `start.cmd` on Windows, or run in this folder:

```bash
cargo build -p mcp --release   # the simulation, again after each change of it
npm install                    # only once
npm run dev                    # then open http://localhost:5180
```

The page stays on this computer: nobody else can open it. For a server there is a container: [docs/hosting.md](../../docs/hosting.md).
 Teams are kept in the browser, and "Download" and "Copy link" take them elsewhere.
  "Copy link to this simulation" also takes the map, the number of runs and the chance along. The link holds all of that and the server
  stores nothing, so whoever opens it sees the same runs played again. After an update of the simulation they can end in another way.

## Where it has its facts from

`server/facts.ts` reads skills, upgrades, weapons, consumables, maps, foes and what every character has by itself, such as health, energy
and attribute points, from `world/world.db`, and heroes and summoning stones from the
tables of `gw-data`. Nothing about the game is written down here a second time.

Pictures, costs and descriptions of skills are shown as the Guild Wars Wiki has them. The browser loads them from there (`src/wiki.ts`), and
they are kept neither in this repository nor by the server of the page. Until the wiki has answered, or without it, the page shows initials,
and costs and effects as the database has them. Searching, sorting and the simulation always go by the database.

The simulation is `mcp simulate --party FILE --json`. `src/numbers.ts` works out what it is told: ranks, health and energy with all runes,
weapons and food in them. So the numbers on the page are those that are simulated.

## Presets

`src/presets.json` has what the working general builds of the PvX wiki play: skills, attributes, gear and the name of the page, but none of
its texts. After changes there, export the
[category](https://gwpvx.fandom.com/wiki/Category:All_working_general_builds) with
[Special:Export](https://gwpvx.fandom.com/wiki/Special:Export) into a file outside of the repository, and run:

```bash
npm run presets -- FILE
```

It tells what it could not read, and what a page leaves open. Teams are described in words there, so `scripts/pvx/teams.ts` says who is in
them, and `scripts/pvx/pages.ts` has what was read by hand. The tests check that the game would take every preset.

## What the game would not allow

Two elite skills, a rune of another profession, more than 200 attribute points and so on are marked, but can be simulated all the same.
Weapons, shields and focus items without the [rank that they need](https://wiki.guildwars.com/wiki/Requirement) are allowed. The page says
how much less they are worth, and the simulation counts it, also when the rank changes during a fight.
The page counts with characters of level 20 who have done both quests for attribute points, and titles have their highest rank
until somebody chooses another one.

## Checks

```bash
npm run types
npm run build   # what the container shows
npm test
```
