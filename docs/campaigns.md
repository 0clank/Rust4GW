# Campaigns in the simulated game

`mcp campaign` plays a whole story without the game, with the same bot that plays it in the game: from a new character to the last mission. It is
one game from the first step to the last, so the character only has what it got on its way: levels, skills, gold, armor and heroes.

```bash
cargo run -p mcp --release -- campaign Factions
cargo run -p mcp --release -- campaign Factions --profession mesmer --side luxon --seed 3
cargo run -p mcp --release -- campaign Factions --from 50 --last 120 --talks
```

It prints one line for each step: how long it took in the game, where the character is then, its level, skills and gold, and how often it died.

| Option | What it does |
|---|---|
| `--profession` | the class of the new character. Warrior if it is missing |
| `--side` | `kurzick` or `luxon`. Kurzick if it is missing |
| `--from` | begins with this step, as if all before it were done. The character then has their quests, also those that are not at their end yet, outposts and second profession, and gets the skills and the gear in the towns. It has the level from `grown` in the data of the campaign, which simulated stories had at that step, and less gold, because it has killed nothing |
| `--last` | ends after this step |
| `--seed` | other luck |
| `--teams` | a file with your own teams, such as `conf/teams.json`. Its mercenary heroes join in Kaineng Center, at level 20 and without weapons and runes, as the wiki has them for another character |
| `--no-quick-heroes` | without the heroes of Eye of the North and M.O.X. |
| `--side-quests` | with the quests that the story does not need |
| `--talks` | also everything that the bot says, how far the quests came, and who stood around the player when it died |
| `--json` | a line of JSON for each step, for a program |

The website shows such a story step by step and lets a browser play one: [Campaign simulator](../tools/website/README.md#campaign-simulator). It reads the lines
of `--json`, which `crates/gw-simulate/src/campaign/told.rs` writes:

- `{"is": "story", "steps": [[10, "Monastery Overlook", "quest"], …]}` comes first. A step is a `quest`, a `mission`, `gear`, `heroes` or `points`.
- `{"is": "step", …}` after each step, with its `events`, such as `[241, "level", 10]` for level 10 after 241 seconds. The others are `map`, `quest`,
  `reward`, `skill`, `gear`, `died`, `defeat`, `again` for a new try and `left` for a step that is left out.
- `{"is": "end", …}` comes last.

`simulation campaign-maps NAME`, the program for browsers, tells which maps the steps of a campaign and their bots can lead to.

If a step fails, it is told, its quests are done as if the user had played it, and the bot goes on with the next one.

## Where everything comes from

| What | From |
|---|---|
| The steps | `bots/campaign`, as in the game |
| Ground, foes, people, henchmen, traders and what trainers teach | `world/world.db` and `world/ground.db` |
| Rewards of quests | the wiki texts in `world/world.db` |
| Missions | `world/missions`, see [missions.md](missions.md) |
| Quests, new characters, and whoever nobody has recorded | `world/campaigns/NAME.json` |

Foes have the levels of normal mode. Of those who stand in the open, only the ones whom the story needs are there, and
the priests at the shrines, who sell the blessing for faction points.

## The file of a campaign

All names of maps, quests, skills and items are those of the bots, see [bot-format.md](bot-format.md). `who` is always a name and a map.

| Field | What it says |
|---|---|
| `sources` | the pages of the wiki, and what is assumed because neither the wiki nor a recording has it |
| `begins` | where a new character stands, its experience and gold, and its first skills and quest by profession |
| `levels` | the levels of the henchmen in an outpost, if it is not 20 |
| `henchmen` | skills of henchmen whom the recordings do not show well enough. `[skill, from, to]` is only for these levels |
| `grown` | the level that simulated stories had at a step, for whoever begins there with `--from` |
| `prices` | of materials where nobody has recorded a trader |
| `people` | who stands where, if nobody has recorded it |
| `gates` | whoever brings the party to another map, and for which answer. With `only_with` only while that quest is in the log |
| `missions` | outposts whose mission has another map, such as the two of Vizunah Square |
| `arrivals` | where the party stands on a map that nobody has recorded |
| `heroes` | the skills and ranks of heroes when they join, at level 20 and without runes |
| `volunteers` | who gives which heroes when the player talks to them, for which answer and from which level on |
| `lifts` | maps with [Journey to the North](https://wiki.guildwars.com/wiki/Journey_to_the_North): a character below level 20 fights there as one of level 20 |
| `objects` | what the player has to use for a quest |
| `second_profession` | who gives it, for which answers, and after which quests |
| `fighters` | those who fight at the side of the party for a quest |
| `quests` | see below |

A quest has `from` and `to`, the quests that it `needs`, the skills that it `teaches` when it is taken, and its `parts`, which have to be done one
after the other:

| Part | Done when |
|---|---|
| `{"talk": who}` | the player has talked to them |
| `{"reach": map}` | the party is there |
| `{"company": n}` | so many are in the party |
| `{"points": n}` | the player has so many unspent points of its side |
| `{"bring": [model, n, name]}` | the player has so many of an item. Each foe with this in its name leaves one |
| `{"fight": {…}}` | the foes that came when the party was near are dead, and whoever must live does. Without foes, when the party is near. With `about`, the number of a model, something lies there, and the player has to pick it up after the fight |
| `{"hand": who}` | the player has talked to them with that in its hands. If it is lost, as on the way to another map, the fight begins anew |
| `{"play": {…}}` | a mission in the format of `world/missions` is won. For whatever `fight` cannot say |

| `{"hero": name}` | at once: one of the `heroes` joins |
| `{"begins": quest}` | at once: this quest is in the log from now on |
| `"ends"` | at once: the quest is over, and nobody has a reward for it. Such a quest has no `to`, and one that only comes by itself no `from` |

`together`, such as `[0, 5]`, are the first and the last of the parts, counted from 0, during which somebody goes along who does not go to another
map. If the party leaves the map before the last of them is done, it has to begin again with the first: to fetch
[the volunteers](https://wiki.guildwars.com/wiki/The_Defenders_of_the_Forest) once more, for example.

The account has all skills for the builds of the quick heroes, because other characters of it have played before.

A test reads the file for both sides, so a wrong name is found at once.
