# Work of others in this program

The program is derived from [BotsHub](https://github.com/0clank/BotsHub), Apache 2.0, see `LICENSE`.

## Guild Wars Wiki

What `world/world.db` says about levels, foes, areas, skills and gear, in the tables without `seen`, is from the
[Guild Wars Wiki](https://wiki.guildwars.com). Foes, areas, skills, NPCs (`wiki_npc`) and quests (`wiki_quest`) name their page. Only facts were taken, none
of its texts, which are under the GNU Free Documentation License.
Which maps are towns and outposts, with their campaign and region (`crates/gw-data/src/outposts.txt`), is from there too.
What one has to do in a quest (`wiki_quest_step`) is what the quest log of the game says, as the wiki has it.

## PvX wiki

The builds and teams that the build editor offers (`tools/build-editor/src/presets.json`) are from the
[PvX wiki](https://gwpvx.fandom.com), and each links its page. Only facts were taken: skills, attributes, gear and names, none of its texts
and pictures.

## Py4GW_Reforged_Native

Where the game keeps its functions for the messages of the server, and what the messages about fights hold
(`crates/gw-memory/src/inject/fights.rs`, `crates/gw-core/src/fight.rs`), is from the source of
[Py4GW_Reforged_Native](https://github.com/apoguita/Py4GW_Reforged_Native), Apache 2.0. No code was taken from it.

## GWToolboxpp

The squares of the world map that can be uncovered (`crates/gw-data/src/generated/cartography.rs`) are from
[GWToolboxpp](https://github.com/gwdevhub/GWToolboxpp), by way of BotsHub. How `Gw.dat` and the ground of the maps in it are
read (`crates/gw-record/src/landscape`), and the list of the maps there (`maps.txt`), are ported from it directly.
So is the list of the exits of each map in the map viewer (`tools/map-viewer/src/portals.json`), from its `portal_connections.json`.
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
