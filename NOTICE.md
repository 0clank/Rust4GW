# Work of others in this program

The program is derived from [BotsHub](https://github.com/0clank/BotsHub) by caustic-kronos, Gahais and others, Apache 2.0, see `LICENSE`. It
was written anew in Rust, JSON and Python. The authors of each part are in its
[CREDITS.md](https://github.com/0clank/BotsHub/blob/master/CREDITS.md), and those of a Python bot also at the top of its file.

Not everything in BotsHub is under Apache 2.0. The next two parts are what its `CREDITS.md` says about that.

## GWA2

How the game is found, read and given commands, and the tables of IDs, are ported from the files `GWA2*.au3` of BotsHub. That is most of
`crates/gw-memory`, `crates/gw-api` and `crates/gw-data`, and places in other crates that name one of these files. They are from
[GWA2](https://github.com/JAG-GW/GWA2) by gigi, MrZambix, tjubutsi, Greg-76 and KleuTSchi, with changes by caustic-kronos and Gahais, under
the [GNU Lesser General Public License](https://www.gnu.org/licenses/lgpl-3.0.html). BotsHub does not say which version of it. These parts
stay under that licence.

## Bots without a licence

Their authors shared them in forums or on GitHub and named no licence, so nobody but them can give one. Where a file names Apache 2.0 all
the same, that is for what BotsHub and Rust4GW changed. If one of them is yours and you want it changed or removed, please open an issue.

| Here | Authors of the original |
|---|---|
| `bots/farms/cathedral_of_flames` | DeeperBlue and somebody unknown |
| `bots/farms/elite_tomes`: bosses, outposts and ways | XLeek, Py4GW Reforged |
| `bots/farms/feathers` | Blake777 |
| `bots/farms/gemstone_margonite`, `gemstone_stygian`, `gemstone_torment` | TonReuf |
| `bots/farms/raptors` | Rattiev |
| `bots/farms/vaettirs` | gigi |
| `bots/missions/fow_tower_of_courage` | Zaishen, RiflemanX, Monk Reborn |
| `bots/missions/underworld` | Akiro, The Great Gree |
| `bots/titles/lightbringer` | Unknown, from a bot called OmniTitle |
| `bots/vanquishes/ferndale`, `mount_qinkai`, `silent_surf`, and the way in `crates/gw-sim/src/demo.rs` | The same |
| `bots/campaign`: ways, dialogs and order, and some places of people in `world/campaigns/factions.json` | Sky, Apo and others of Py4GW Reforged |
| `bots/missions/prophecies`, `bots/missions/nightfall`, and in `bots/missions/factions` the bots `minister_chos_estate` and `vizunah_square`: places and dialogs | The same |
| `tools/website/src/nick/places.ts`: where Nicholas the Traveler stands on 16 maps | Authors of the farms for him in Py4GW Reforged |

## Guild Wars Wiki

What `world/world.db` says about levels, foes, areas, skills and gear, in the tables without `seen`, is from the
[Guild Wars Wiki](https://wiki.guildwars.com). Foes, areas, skills, NPCs (`wiki_npc`) and quests (`wiki_quest`) name their page. Only facts were taken, none
of its texts, which are under the GNU Free Documentation License.
Which maps are towns and outposts, with their campaign and region (`crates/gw-data/src/outposts.txt`), is from there too.
What one has to do in a quest (`wiki_quest_step`) is what the quest log of the game says, as the wiki has it.
Which missions there are, their order, and what `bots/missions/prophecies` and the folders next to it say about them, is from there too, in
our own words.

## PvX wiki

The builds and teams that the build editor offers (`tools/website/src/build-editor/presets.json`) are from the
[PvX wiki](https://gwpvx.fandom.com), and each links its page. Only facts were taken: skills, attributes, gear and names, none of its texts
and pictures.

## Py4GW_Reforged_Native

Where the game keeps its functions for the messages of the server, and what the messages about fights hold
(`crates/gw-memory/src/inject/fights.rs`, `crates/gw-core/src/fight.rs`), and where it keeps the henchmen
(`crates/gw-api/src/henchmen.rs`), which quest is active (`crates/gw-api/src/quests.rs`) and the learned skills
(`crates/gw-api/src/learning.rs`), is from the source of
[Py4GW_Reforged_Native](https://github.com/apoguita/Py4GW_Reforged_Native), Apache 2.0. No code was taken from it.

## IBM Plex Sans

The font of the window (`apps/bot/fonts`) is [IBM Plex Sans](https://github.com/IBM/plex), © 2017 IBM Corp., under the SIL Open Font
License 1.1, see `apps/bot/fonts/LICENSE.txt`. The files are those of version 2.0.0 of the npm package `@ibm/plex-sans`, unpacked to TTF.

## GWToolboxpp

The squares of the world map that can be uncovered (`crates/gw-data/src/generated/cartography.rs`) are from
[GWToolboxpp](https://github.com/gwdevhub/GWToolboxpp), by way of BotsHub. How `Gw.dat` and the ground of the maps in it are
read (`crates/gw-record/src/landscape`), and the list of the maps there (`maps.txt`), are ported from it directly.
So is the list of the exits of each map in the map viewer (`tools/website/src/map-viewer/portals.json`), from its `portal_connections.json`.
Which exit leads to which map (`crates/gw-data/src/connections.txt`) is from its `portal_connections.json`.
The map viewer shows it too.

MIT License, Copyright (c) 2024 Guild Wars Dev Hub

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## gw1-database

Where bosses stand on the map of the world, their German names and their elite skills (`crates/gw-record/src/world/bosses.sql`) are from
[gw1-database](https://github.com/build-wars/gw1-database) and GWToolboxpp. The first is under the MIT License too, with the same text as
above and this line: Copyright (c) 2015 Smiley <smiley@chillerlan.net>

## GuildWarsMapBrowser

How a file of `Gw.dat` is unpacked and where the heights of a map are (`crates/gw-record/src/landscape/inflate.rs` and
`map_file.rs`) is from [GuildWarsMapBrowser](https://github.com/Jonathan-Greve/GuildWarsMapBrowser) by Jonathan Bjørn Greve.

Custom License

Copyright (c) [2023] [Jonathan Bjørn Greve]

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

1. The above copyright notice, this permission notice, and a link to the original repository (https://github.com/Jonathan-Greve/GuildWarsMapBrowser) shall be included in all
copies or substantial portions of the Software.

2. Users must provide credit to the original author [Jonathan Bjørn Greve], either by including the author's name and a link to the original repository (https://github.com/Jonathan-Greve/GuildWarsMapBrowser) in the documentation, or by visibly displaying the author's name and the link to the original repository in any derived software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
