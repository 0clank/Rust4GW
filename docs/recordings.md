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
| `ground` | Once on a map whose ground is not in `world/ground` yet, 3 s after it has loaded: the walkable pieces, which of them are linked, and the ways out |
| `worn` | Once on each map: what the player wears, with the bytes for damage and armor |
| `hero_worn` | Once for each own hero on each map: the items it wears and holds, like `worn`, and the numbers of those in its hands. In a real run it had all five pieces of armor |
| `hit` | The server says that `agent` lost or got health and who did it (`by`): `name` such as `damage`, `critical` or `armor_ignoring`, `part` of the most health (below 0 is damage), the same in `points` if the most health is known. It came `ago` ms before `t`. In a real run the hits on the player added up exactly to the lost health |
| `told` | Another message of the server about a fight: `agent`, `target` if there is one, `name` such as `attack_started`, `attack_failed` (blocked or missed), `interrupted`, `knocked_down` or `effect_added`, and its `value`. Without `name` it is not known what `id` means |
| `missed` | So many of these messages were lost |
| `morale` | Death penalty or bonus of a member of the party |
| `casts` | Somebody begins to use a skill |
| `recharges` | A skill of the party has been used and recharges |
| `effect` | An effect on somebody of the party begins, begins again while it is on, or ends, and how long it lasts in all |
| `target`, `died`, `revived` | |
| `name` | The name of an NPC, in the language of the game |
| `talk` | An NPC shows a page of its dialog: its `text`, the `offers` with number and text, and `after`, the answer that led there |
| `shop` | An NPC has opened its shop: `kind` such as `merchant`, `trader`, `collector` or `crafter`, and its `wares` with name, model, value and number of pieces |
| `price` | A trader has named the price of one of its wares, by the number of the item |
| `step`, `message`, `dialog`, `chest`, `user` | What the bot reports |
| `end` | Why the run has failed, or `null` |

The game is looked at 10 times in a second. For the party, and everybody who fights or is within 1500 of the player, a change of
effects is written at once, and steps 5 times in a second. Health is written at once too, until the first `hit` shows that the
server is heard: then once in a second, but the first loss and death still at once. All others are written once in a second. In outposts only the own party and the NPCs are recorded.

Names, dialogs and shops come from the messages of the game to its own window, so an NPC has only the pages and wares that were
opened. Not tried in the game yet: names, shops and prices.

To hear the server, a recording changes a table in the game, which stays so until the game is closed. If that is not possible, a
`message` says why, and the recording goes on without `hit` and `told`. Then each drop of `h` is a hit, but two within 0.1 s look
like one.

Not in it: whether an attack was blocked or missed (`attack_failed` has the values 0, 1 and 4, and nobody knows yet which is which), which hex or enchantment a foe has, the energy of foes, adrenaline
skills without recharge, and items picked up while the user plays by hand.

How often a skill was used cannot be told from one kind of line. A skill without recharge has no `recharges`, and one without
casting time mostly has no `casts`. In a real run Death Blossom had 20 `casts` and 1 `recharges`, and nobody knows why yet. So
the overview shows both numbers. A foe with `died` at the same `t` as its `seen` was dead before, and is no kill.

The energy of heroes of other players cannot be read. For several accounts, record each client.

## Maps, foes and NPCs

After each recorded run, the window and `mcp record` add what the run tells to the folder `world`. It grows with every run:

| File | Content |
|---|---|
| `world/maps/239 Wajjun Bazaar.json`, one for each map | Each place where a foe was first seen: kind, position, direction, group, and the way it walked until a fight began. `seen` and `of` say in how many visits it was there, of those that came close |
| `world/npcs/81 Ascalon City.json`, one for each map, also for outposts | All NPCs: name, model, level, place, each page of the dialog that somebody has opened, with the numbers that a bot sends as answers and the quests they are about, and what they sell. `price` is the lowest and the highest gold that was asked for `pieces` of it. Merchants sell for twice the value. Collectors and crafters want items and materials, which the game does not tell here, so they have no price: look at the text |
| `world/foes/Mantid Drone/4219.json`, one for each kind of foe | `known` is what the wiki says, `seen` what the recordings say, with its own numbers for each map, mode and level, because the same foe can be stronger elsewhere: maximum health, attack time, speed in a fight and on patrol, the distance at which it notices the party, how its attacks ended and how much they took from the player, and its skills with how often and how soon again |
| `world/areas/Wajjun Bazaar.json`, one for each area, mission and dungeon | What the wiki says: the foes with their levels and their files, which are bosses or only there for a quest, about how many have to die for a vanquish, and the ways out. The program only reads it |
| `world/skills/monk.json`, one for each profession, `common` and `monster` | What each skill costs and does (`does`, in fixed words), its numbers for each rank (`values`), and what it is good against (`strong_against`): foes `weak to` a kind of damage, kinds of creatures, or states such as `burning`. From the wiki, the program only reads it |
| `world/ground/239 Wajjun Bazaar.json`, one for each map | The walkable ground, as pieces with walls on their left and right. In one line, for programs. The first recording that has it writes it, and it never changes |
| `world/levels.json` | What the wiki says about each level: health, armor and damage. Written by hand, the program only reads it |

`cargo run -p mcp --release -- world` adds all recordings that are not in yet, also old ones, and shows what is known and what is
missing for each foe. The game does not have to run. With `--again` it works out everything anew, for after an update that reads
recordings better. What is under `known` stays, and nothing is changed if a recording is gone.

The files get long. `cargo run -p mcp --release -- facts` shows only what is asked for:

| Call | Shows |
|---|---|
| `facts` | All maps with their visits and groups |
| `facts --map Wajjun --hard` | Its groups with places and patrols, and each foe in one line |
| `facts --npc merchant`, `facts --npc "iron ingot"` | NPCs with this in their name, or who sell something with it: place, dialogs, wares and prices. With `--map` only those from there |
| `facts --gear vampiric` | What armor, weapons, mods, runes and insignias with this name give, from `world/gears` |
| `facts --skill "shadow form"` | What a skill costs and does, and what it is strong against, from `world/skills` |
| `facts --against burning` | The skills that are strong against foes weak to a kind of damage (`fire`), a creature (`undead`) or a state (`burning`) |
| `facts --foe "Mantid Drone"` | All numbers and skills of a foe, and what the wiki says |

The MCP server has the same as `world_facts`. The skill `/update-world` tells Claude Code how to keep the files up to date.

- Each value has a count of how often it was seen, because slowed, hasted or weakened foes show other ones.
- `known` in the files of maps and foes is for what other sources say, such as the wiki. The program never changes it. A foe
  gets its name from there if map, profession and level fit only one entry. Those that `world/areas` lists for the map go first. Such numbers are where to start, measured ones win:
  the report shows both, and says so if the level is not that of the wiki.
- Recordings from before 2026-12-23 have no health and no attack times. Of speeds, only that of patrols can be worked out from
  the places.
- No names of players and no times are in these files, so they can go into the repository.
- The file of a foe is called by its model, the number of the kind in the game. One that only the wiki knows is called by its level.
  A name can have several files, because the same mob has several models. Foes without a name are in `Unnamed`, and move when a
  file with their model under `known` is there.
- In the files of foes, `weak_to` and `resists` are kinds of damage, `creature` is for skills that are strong against one, and
  `"fleshy": false` means no bleeding, no poison, no disease, and no corpse. Numbers in `armor` can be below 0.
- Builds are not in here, they are in the bots. What the player wore and had is in each recording.
- A foe faster than 250 is after somebody, so that is no patrol. One that uses a skill further away than 2500 does not fight.
- Groups are a guess: foes that stand within 400 of each other. A patrol has only the part that was seen.
- Of the most health of a foe, the game knows nothing until the foe was hurt.
- Several clients on the same map at the same time count as several visits.

### Visit all NPCs of a map

The bot "Vanquish and Visit NPCs" in `bots/utilities` begins where the player stands. Outside it kills all foes first and then goes
to the NPCs it has seen, in an outpost it only visits them. It opens their dialogs and asks traders for the prices of all wares. It is
always recorded. Its rules for answers:

- It opens everything once, except answers that take or end a quest, whose text is not known, or whose text has an English or German
  word for travelling, missions, fights, agreeing, or giving gold and items. Those are written down without choosing them.
- A text that gives no sign of a journey can still lead to another map. Then it goes back to the outpost and never chooses that
  answer of that NPC again. Outside it stops, and says so.
- What is offered depends on the character and its quests, so another character can bring more.

## Save the skills

`cargo run -p mcp --release -- skills` writes `data/skills.json` with all skills: costs, times, attribute, and the values at
the ranks 0 and 15. Fields that end in `_id` or `_bits` are numbers as the game has them. Descriptions are not in it.

`cargo run -p gw-tools -- skills` puts these numbers into `gw-sim`, so that it has them without the file. Run it again after a
change of the game.
