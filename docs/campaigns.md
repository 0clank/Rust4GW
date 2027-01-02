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
| `--from` | begins with this step, as if all before it were done. The character then has their quests, outposts and second profession, and gets the skills and the gear in the towns. It has less experience and gold, because it has killed nothing |
| `--last` | ends after this step |
| `--seed` | other luck |
| `--talks` | also everything that the bot says, how far the quests came, and who stood around the player when it died |
| `--json` | a line of JSON for each step, for a program |

If a step fails, it is told, its quests are done as if the user had played it, and the bot goes on with the next one.

## Where everything comes from

| What | From |
|---|---|
| The steps | `bots/campaign`, as in the game |
| Ground, foes, people, henchmen, traders and what trainers teach | `world/world.db` and `world/ground.db` |
| Rewards of quests | the wiki texts in `world/world.db` |
| Missions | `world/missions`, see [missions.md](missions.md) |
| Quests, new characters, and whoever nobody has recorded | `world/campaigns/NAME.json` |

Foes have the levels of normal mode. Of those who stand in the open, only the ones whom the story needs are there.

## The file of a campaign

All names of maps, quests, skills and items are those of the bots, see [bot-format.md](bot-format.md). `who` is always a name and a map.

| Field | What it says |
|---|---|
| `sources` | the pages of the wiki, and what is assumed because neither the wiki nor a recording has it |
| `begins` | where a new character stands, its experience and gold, and its first skills and quest by profession |
| `levels` | the levels of the henchmen in an outpost, if it is not 20 |
| `henchmen` | skills of henchmen whom the recordings do not show well enough. `[skill, from, to]` is only for these levels |
| `prices` | of materials where nobody has recorded a trader |
| `people` | who stands where, if nobody has recorded it |
| `gates` | whoever brings the party to another map, and for which answer |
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
| `{"fight": {…}}` | the foes that came when the party was near are dead, and whoever must live does. Without foes, when the party is near |
| `{"play": {…}}` | a mission in the format of `world/missions` is won. For whatever `fight` cannot say |

A test reads the file for both sides, so a wrong name is found at once.
