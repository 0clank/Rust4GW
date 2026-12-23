# Recordings and the skill file

Both are made on the user's PC, only by reading the game. The MCP server (`mcp.md`) gives an AI short
summaries of them, never the whole files.

To make a bot of what you play, see "Record a bot by playing" in `bot-format.md`.

## Record a run

- **Runs of a bot:** switch on "Record each run" in the settings of the window, below "Files".
- **Runs played by hand:** `cargo run -p mcp --release -- record`, and Ctrl+C at the end. With several clients, start it once for
  each, with the number that it shows.

The files are in `logs/recordings`, which git ignores: the names of heroes and the times can show who plays. The name of the
character is left out.

A file has one JSON object for each line. `t` is the time in milliseconds since the beginning, and `is` says what it is:

| `is` | Holds |
|---|---|
| `start` | Bot and file, and `clock`: milliseconds since 1970, to lay the recordings of several clients next to each other |
| `map` | Name, and whether it is an explorable area. Agents have new numbers after it |
| `party` | The player and the own heroes with professions, attributes and skills. Again whenever something of it changes |
| `seen`, `gone` | Somebody comes into sight or leaves it: side, model, level, professions |
| `stats` | Whenever one changes: maximum health and energy, seconds between two attacks, what that is multiplied with, weapon, regeneration. 0 is not known yet |
| `places` | Those who changed: `a` agent, `x`, `y`, `hp` and `en` in percent, `fx` effect bits, `kd` knocked down, `h` points of health, `v` speed, `r` direction in degrees, `p` level of the ground, `f` fights |
| `moves` | Somebody who fights, or one of the party, changes the state or animation of the body, such as for an attack |
| `worn` | Once on each map: what the player wears, with the bytes for damage and armor |
| `morale` | Death penalty or bonus of a member of the party |
| `casts` | Somebody begins to use a skill |
| `recharges` | A skill of the party has been used and recharges |
| `effect` | An effect on somebody of the party begins, begins again while it is on, or ends, and how long it lasts in all |
| `target`, `died`, `revived` | |
| `step`, `message`, `dialog`, `chest`, `user` | What the bot reports |
| `end` | Why the run has failed, or `null` |

The party is written up to 5 times in a second, and so is everybody who fights or is within 1500 of the player. All others
once. In outposts only the own party is recorded.

Not in it: what a foe aims at (its direction gives a hint), damage numbers, what blocks or misses, casts shorter than 0.2 s, skills without casting time of foes, adrenaline
skills without recharge, dialogs and items picked up while the user plays by hand.

How often a skill was used cannot be told from one kind of line. A skill without recharge has no `recharges`, and one without
casting time mostly has no `casts`. In a real run Death Blossom had 20 `casts` and 1 `recharges`, and nobody knows why yet. So
the overview shows both numbers. A foe with `died` at the same `t` as its `seen` was dead before, and is no kill.

The energy of heroes of other players cannot be read. For several accounts, record each client.

## Maps and foes

After each recorded run, the window and `mcp record` add what the run tells to the folder `world`. It grows with every run:

| File | Content |
|---|---|
| `world/maps/239 Wajjun Bazaar.json`, one for each map | Each place where a foe was first seen: kind, position, direction, group, and the way it walked until a fight began. `seen` and `of` say in how many visits it was there, of those that came close |
| `world/foes.json` | Each kind of foe, with its own numbers for each map, mode and level, because the same foe can be stronger elsewhere: maximum health, attack time, speed in a fight and on patrol, the distance at which it notices the party, and its skills with how often and how soon again |
| `world/party.json` | Each build that was played, of the player and the heroes: attributes without and with runes, health, energy, armor pieces, weapons, upgrades and titles |
| `world/levels.json` | What the wiki says about each level: health, armor and damage. Written by hand, the program only reads it |

`cargo run -p mcp --release -- world` adds all recordings that are not in yet, also old ones, and shows what is known and what is
missing for each foe. The game does not have to run. With `--again` it works out everything anew, for after an update that reads
recordings better. What is under `known` stays, and nothing is changed if a recording is gone.

The files get long. `cargo run -p mcp --release -- facts` shows only what is asked for:

| Call | Shows |
|---|---|
| `facts` | All maps with their visits and groups, and all builds |
| `facts --map Wajjun --hard` | Its groups with places and patrols, and each foe in one line |
| `facts --foe "Mantid Drone"` | All numbers and skills of a foe, and what the wiki says |
| `facts --who player` | A build: ranks, runes, health, skills and what is worn |

The MCP server has the same as `world_facts`. The skill `/update-world` tells Claude Code how to keep the files up to date.

- Each value has a count of how often it was seen, because slowed, hasted or weakened foes show other ones.
- `known` in the files of maps and foes is for what other sources say, such as the wiki. The program never changes it. A foe
  gets its name from there if map, profession and level fit only one entry. Such numbers are where to start, measured ones win:
  the report shows both, and says so if the level is not that of the wiki.
- Recordings from before 2026-12-23 have no health and no attack times. Of speeds, only that of patrols can be worked out from
  the places.
- No names of players and no times are in these files, so they can go into the repository.
- The numbers of a build are those that it had for the longest time on the map, not the last ones.
- A foe faster than 250 is after somebody, so that is no patrol. One that uses a skill further away than 2500 does not fight.
- Groups are a guess: foes that stand within 400 of each other. A patrol has only the part that was seen.
- Of the most health of a foe, the game knows nothing until the foe was hurt.
- Several clients on the same map at the same time count as several visits.

## Save the skills

`cargo run -p mcp --release -- skills` writes `data/skills.json` with all skills: costs, times, attribute, and the values at
the ranks 0 and 15. Fields that end in `_id` or `_bits` are numbers as the game has them. Descriptions are not in it.

`cargo run -p gw-tools -- skills` puts these numbers into `gw-sim`, so that it has them without the file. Run it again after a
change of the game.
