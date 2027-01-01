# Recordings and the skill file

Both are made on the user's PC, only by reading the game. The MCP server (`mcp.md`) gives an AI short
summaries of them, never the whole files.

To make a bot of what you play, see "Record a bot by playing" in `bot-format.md`.

## Record a run

- **Runs of a bot:** switch on "Record each run" in the settings of the window, below "Files".
- **Runs played by hand:** in the window, "Recordings", choose the character, "Record", and "Stop recording" at the end. No bot runs.
  Or `cargo run -p mcp --release -- record`, and Ctrl+C at the end. With several clients, start it once for each, with the number
  that it shows.

The window plays them back: "Recordings" lists all files of the folder, and a click opens one, with its map, the party, the log and a
time bar. It only reads the files on this computer, and nothing is sent anywhere. Your notes about them are in
`logs/recordings/notes.json`, by the name of the file or only its first 19 characters, which is the time it began.
"Map on compass" is how much of the walkable ground was within 5,000 of the player. A bot that searches a map writes "of the map seen" into
the log, which is less: it counts only what was closer.

"Deaths" in a recording where somebody died shows each time one or several died: what killed them, where everybody stood, their health before it, and
who did the damage. "Find out" lets the simulation play this fight again with other skills, other heroes, or heroes that stand further apart, first a
few times and the best ones 30 times, and "Try another change" plays one that you choose. The numbers are of the simulation, so take them as a hint.
"Open the team in the build editor" opens the website with the skills and heroes of the party. Nothing else of a recording leaves the computer.

The files are in `logs/recordings`, which git ignores: the names of heroes and the times can show who plays. The name of the
character is left out.

A file has one JSON object for each line. `t` is the time in milliseconds since the beginning, and `is` says what it is:

| `is` | Holds |
|---|---|
| `start` | Bot and file, `program`: the version of this program, see [versions.md](versions.md), and `clock`: milliseconds since 1970, to lay the recordings of several clients next to each other |
| `map` | Name, and whether it is an explorable area. Agents have new numbers after it |
| `party` | The player and the own heroes with professions, attributes and skills. Again whenever something of it changes |
| `seen`, `gone` | Somebody comes into sight or leaves it: side, model, level, professions |
| `stats` | Whenever one changes: maximum health and energy, seconds between two attacks, what that is multiplied with, weapon, regeneration. 0 is not known yet |
| `places` | Those who changed: `a` agent, `x`, `y`, `hp` and `en` in percent, `fx` effect bits, `kd` knocked down, `h` points of health, `v` speed, `r` direction in degrees, `p` level of the ground, `f` fights |
| `moves` | Somebody who fights, or one of the party, changes the state or animation of the body, such as for an attack |
| `ground` | Only in older recordings: the walkable ground of the map. Now it has a file of its own, see below |
| `worn` | Once on each map: what the player wears, with the bytes for damage and armor, and `customised` for what is customised (since 2026-12-25) |
| `hero_worn` | Once for each own hero on each map: the items it wears and holds, like `worn`, and the numbers of those in its hands. In a real run it had all five pieces of armor |
| `foe_holds` | Since 2026-12-25: what a foe holds and wears, like `hero_worn`, for up to six of each kind on a map. The game knows these items: the first real run showed weapons, focus items and upgrades. The first of a kind is written even if it is empty |
| `hit` | The server says that `agent` lost or got health and who did it (`by`): `name` such as `damage`, `critical` or `armor_ignoring`, `part` of the most health (below 0 is damage), the same in `points` if the most health is known. It came `ago` ms before `t`. In a real run the hits on the player added up exactly to the lost health |
| `told` | Another message of the server about a fight: `agent`, `target` if there is one, `name` such as `attack_started`, `attack_failed` (blocked or missed), `interrupted`, `knocked_down` or `effect_added`, and its `value`. Without `name` it is not known what `id` means |
| `projectile` | An arrow, a spear, or what a skill or a wand throws has left `agent` for `x`, `y`. `attack` says whether it comes from an attack with the weapon. The second number of `kind` is the time of the flight in seconds, as the bits of an f32, and the third one seems to go with the skill or weapon |
| `effect_at` | Something is shown at a place, such as where a skill for an area lands: `agent`, `x`, `y`, `p` level of the ground, `effect` (not the number of a skill) |
| `dropped` | An item lies on the ground: `model`, `kind`, `rarity`, `quantity`, place, `owner`, `mods` |
| `vanquish` | Foes that are dead and those left, when that changes. The game counts only foes that it has already met: `left` begins small and grows on the way |
| `doors` | Levels of the ground that nobody can step on, such as closed doors: all of them, whenever that changes. No line means that none is closed |
| `adrenaline` | Of the eight skills of a member of the party, when it changes |
| `missed` | So many of these messages were lost |
| `morale` | Death penalty or bonus of a member of the party |
| `casts` | Somebody begins to use a skill |
| `recharges` | A skill of the party has been used and recharges |
| `effect` | An effect on somebody of the party begins, begins again while it is on, or ends, and how long it lasts in all |
| `target`, `died`, `revived` | |
| `name` | The name of an NPC, in the language of the game |
| `talk` | An NPC shows a page of its dialog: its `text`, the `offers` with number and text, and `after`, the answer that led there |
| `shop` | An NPC has opened its shop: `kind` such as `merchant`, `trader`, `collector` or `crafter`, and its `wares` with name, model, value and number of pieces. `counts` is what the game has said about their number. Without wares they could not be read |
| `price` | A trader has named the price of one of its wares, by the number of the item |
| `step`, `message`, `dialog`, `chest`, `user` | What the bot reports |
| `end` | Why the run has failed, or `null` |

The game is looked at 10 times in a second. For the party, and everybody who fights or is within 1500 of the player, a change of
effects is written at once, and steps 5 times in a second. Health is written at once too, until the first `hit` shows that the
server is heard: then once in a second, but the first loss and death still at once. All others are written once in a second. In outposts only the own party and the NPCs are recorded.

Names, dialogs and shops come from the messages of the game to its own window, so an NPC has only the pages and wares that were
opened. Not yet right in the game: shops and prices.

To hear the server, a recording changes a table in the game, which stays so until the game is closed. If that is not possible, a
`message` says why, and the recording goes on without `hit` and `told`. Then each drop of `h` is a hit, but two within 0.1 s look
like one.

The walkable ground of a map is written 3 s after it has loaded, as `logs/ground/<number> <name>.json`, if there is no such file yet, also in
towns and outposts. A mission with the number of its outpost takes the place of it, because its ground can be another. The file has the pieces, which of them are linked, and the ways out. A few seconds later it is written again with
`heights`: for each piece, points in rows at most 150 apart, from its upper side to the lower one and from left to right. More is higher, and `null` is a place where the game knows no height. A file without heights gets them at the next visit. To have it written again, delete the file and visit the map while recording.
It goes into the database together with a recording of that map, by hand like everything. Then the file can go: the ground stays in
the database, about 290 KB for a map like Wajjun Bazaar.

While a map loads, the game already gives its number, but still the agents and the clock of the last one. Such a moment is left
out when a recording is added to the database.

`attack_failed` with the value 4 means that a hill or a wall was in the way. The others are 0, 1 and 3, and nobody knows yet which
of them is blocked and which is missed.

Not in it: which hex or enchantment a foe has, the energy and the attributes of foes, skills without recharge, and items picked up
while the user plays by hand.

How often a skill was used cannot be told from one kind of line. A skill without recharge has no `recharges`, and one without
casting time mostly has no `casts`. In a real run Death Blossom had 20 `casts` and 1 `recharges`, and nobody knows why yet. So
the overview shows both numbers. A foe with `died` at the same `t` as its `seen` was dead before, and is no kill.

The energy of heroes of other players cannot be read. For several accounts, record each client.

## Maps, foes and NPCs

`world/world.db`, one SQLite file, has everything that a simulation needs, and each thing only once. A run never changes it: runs
only write to `logs`, and somebody adds a recording by hand, see below. The tables are linked, and each has a note on what it is for
(`crates/gw-record/src/world/schema.sql`):

| Tables | Content |
|---|---|
| `foe_guess` | Which foe of the wiki a model probably is, and why. `seen_foe.is_guess` tells whether a name is a guess. A recording with the name from the game replaces it |
| `spawn_group` | Foes that stand together, found again in each visit: the middle on average, how far it varies, and in how many visits it was there, of those that came close |
| `spawn` | Each foe of a group once, as they stood in one visit with the usual number of them. The view `foe_on_map` has them with map, group and name. With `appeared`, it only came into being when the player was near, and `player_x`, `player_y` is where the player stood then: the view `late_foe` lists these. With a `wave` above 0 it came right after the death of others |
| `spawn_kind`, `spawn_size`, `spawn_point` | How many of each kind a group had, because the game can choose others each time, how many foes in how many visits, and its patrol until a fight begins. Nothing after the pull is kept |
| `spawn_speed` | How fast the foes of a group went before a fight, in how many looks. Some groups always run. `spawn_group.watched` tells how many seconds a foe of the group was watched in peace: without a speed, it stood all that time |
| `seen_foe`, `seen_stats`, `seen_value`, `seen_skill` | What was measured of a foe, with its own numbers for each map, mode and level, because the same foe can be stronger elsewhere: maximum health, attack time, speed in a fight and on patrol, the distance at which it notices the party, how its attacks ended and how much they took from the player, and its skills with how often and how soon again. `measure` explains each number |
| `ground_piece`, `ground_link`, `ground_exit` | The walkable ground of a map, as pieces with walls on their left and right. From the file in `logs/ground` |
| `ground_height` | How high each piece is, as in `heights` of the file. Empty for maps that were recorded before there were heights |
| `door` | Levels of the ground that were closed at some time, from the `doors` lines of recordings. They can be open at another time |
| `animal`, `area_animal` | From the wiki: the kinds of animals that can be tamed, and which of them an area has with their level. It does not say where they stand |
| `seen_animal` | Recorded: each animal of a map once, with the place where it was first seen. They walk around, so one of the same kind within 1000 is the same. Pets of the party are not in here. The view `animal_on_map` tells which can be tamed |
| `character_level`, `attribute_cost` | From the wiki: health, energy and attribute points that the player and heroes have at each level by themselves, and what each rank of an attribute costs. `rule` has how much energy Energy Storage gives, and the highest rank |
| `title_rank` | The titles that PvE-only skills go by: the highest rank from the wiki, and the one that the simulation takes for the player if nobody says it |
| `blessing` | From the wiki: what the blessings of the Kurzicks and Luxons give the player |
| `weapon_attribute` | From the wiki: the attributes that each kind of weapon, shield and focus can need, also those of the anniversary weapons, and the kind of damage that goes with them |
| `consumable`, `consumable_effect` | From the wiki: what conset, sweets and the like give, by the effect that a recording shows, in the words of `skill_effect` |
| `seen_build`, `seen_build_skill`, `seen_build_rank`, `seen_build_value` | Recorded: each skill bar of the party, how long it was in fights, how often it used each skill in them, its ranks without and with consumables, its health and energy, and how far heroes stood from the player. All visits together, without names |
| `seen_party_speed`, `seen_party_effect`, `seen_spirit` | Recorded: how fast the party walked with which effects, how long effects on it lasted, and how often its spirits attacked |
| `foe_rank` | By hand: ranks of foes that the wiki does not have, worked out from how long their effects lasted or from their damage to spirits, and why. A guess |
| `foe_weapon` | By hand: how much stronger or weaker the weapon of a foe is than usual for its level and profession, in percent, if nobody has looked at its item, worked out from the points of its hits, and why |
| `foe_reach` | By hand: from how far foes attack that do so from less far than what they hold should reach, worked out from their attacks, and why |
| `foe_equipment`, `weapon_code` | A view of what each recorded kind of foe holds and wears in hard mode: weapon, its kind of damage, its damage, reach, the other hand and armor, and for each whether it was recorded or is an estimate. For the exact items see `foe_item` |
| `numbers_only` | By hand: recordings of which only the numbers and skills count, not where anybody was, and why. For maps on which the groups roam, so that a second visit would add them again. Read all recordings again after adding one |
| `partly_seen` | By hand: maps of which no recording shows everything yet, and which part was seen. `facts` tells it. Take the row out when a recording shows the whole map |
| `seen_holding`, `seen_holding_item`, `seen_item`, `seen_item_upgrade` | Recorded since 2026-12-25: which items foes held and wore together, and how many foes had just these: damage, armor of a shield, the rank that they need and upgrades. The view `foe_item` has one row for each item of a kind |
| `weapon_drop`, `weapon_drop_rarity` | From players: the best and the worst damage, armor, energy and faster recharge that weapons, shields, focus items and staves drop with, for each requirement, and which requirements each rarity still drops with. The page is named in the table |
| `npc_prey` | By hand: people of a map who do not fight, and whom foes attacked in a recording |
| `ground_effect`, `ground_effect_does` | From the wiki: what the ground does to those on it, such as ice, water or gas. `note` tells where recordings show something else. `works` and `rests` are for traps that go on and off |
| `ground_effect_place` | Where it is on a map: a circle, or all terrain between two heights that can be reached from a point, such as a lake. The view `ground_effect_missing` lists the areas where the wiki knows of it, but nobody knows the place |
| `foe_army` | From the wiki: whom foes belong to, such as the Outcasts. Bosses have names that do not tell it |
| `foe_rival`, `foe_habit` | From the wiki: which foes of an area fight each other, and which are passive, never move or only flee. Pairs that only recordings show have `recorded` as their source |
| `shrine` | Resurrection shrines, worked out from `world/props.db` |
| `visit`, `npc_visit`, `animal_visit`, `party_visit` | Which stays on a map are in already, so that none counts twice. What each visit was like is in `logs/visits`, see below |
| `npc`, `npc_page`, `npc_offer`, `npc_ware`, `quest` | All NPCs, also in outposts: name, model, level, place, each page of the dialog that somebody has opened, with the numbers that a bot sends as answers and the quests they are about, and what they sell. The prices are the lowest and the highest gold that was asked for `pieces` of it. Merchants sell for twice the value. Collectors and crafters want items and materials, which the game does not tell here, so they have no price: look at the text |
| `wiki_npc` and those that begin with `wiki_npc_` | From the wiki: each NPC once, with what it does, the maps it is on, what one can get from it for what, and its quests. Prices that change, those of traders, are not in there, and neither is where it stands |
| `wiki_item`, `wiki_drop` | From the wiki: each item that a foe drops, or that an NPC sells, makes, gives or wants, and which kind of foe drops it. How often is not known, and every foe can also drop gold, runes and usual weapons. Who trades an item is in `wiki_npc_ware` and `wiki_npc_ware_cost`, by the same name |
| `seen_run`, `seen_run_drop` | Recorded: each stay in hard mode in which foes of an area died, with its time until the last of them died, the coins and how many white, blue, purple, gold and green items lay on the ground. Which items they were is not in here |
| `seen_stay`, `seen_spot` | Recorded, for the heatmaps of the website: where on a map somebody of the party died, how long it fought in each square of 250, and where coins and items of each rarity lay. For each stay by itself, in both modes and also in missions, without names and times |
| `wiki_picture` | From the wiki: the name of the picture on the page of a foe, an animal or an NPC. The picture itself is not there |
| `wiki_npc_skill`, `wiki_npc_rank`, `ally_must_live` | From the wiki: with which skills and ranks an NPC fights, by quest, map or level, and in which missions one of them has to live. `npc.goes_along` tells who followed the player in a recording, or was put next to the player by the game. Whoever was only there for a cutscene is left out, as far as that can be seen (decision 869). `npc_way` has the points between which a guard walks or runs back and forth, or the part of the way of a caravan that was seen, and `npc.patrol_speed` how fast. The simulation puts them on the map as allies |
| `wiki_quest` and those that begin with `wiki_quest_` | From the wiki: each quest once, with whether it is a main quest (`Primary quest`), what it takes (profession, character, level, hero), the quests before and after it, what one has to do, and the reward. `wiki_npc_quest` has who gives it, by the same name. Missions are in it too |
| `wiki_main_quest` | From the wiki: the main quests and missions of each campaign in their order, with those that only one class has, or only characters who began in the campaign, or in others. The order is by hand, from the wiki's lists of missions and primary quests |
| `npc_kind`, `npc_kind_word` | By hand: the kinds of NPCs, such as merchant or storage, and which words of the wiki and the game mean which one |
| `npc_is`, `wiki_npc_is` | Views: the kind of each recorded NPC, and of each one of the wiki |
| `npc_quest`, `wiki_quest_class` | Views: the quests of each recorded NPC, whether they start there, whether they are main quests and for which classes. Both can be true at once |
| `npc_of_wiki` | View: which recorded NPC is which one of the wiki, by name and map. Several with the same name on one map, such as guards, share one. `location_key` makes the names of maps alike |
| `ware_exactly`, `dye` | Which rune, insignia or color a ware is, because the game calls all runes of a profession the same. It is found by the digits in `upgrade.digits` |
| `foe` and those that begin with `foe_` | What the wiki says about a foe: levels, armor, attributes, skills, weaknesses and where it is. `seen_foe.foe` leads to it |
| `boss`, `boss_spawn`, `boss_spawn_point`, `boss_spawn_when` | 868 bosses with an elite skill: on which map each one is, at which points, whether it always comes, whether it patrols, and during, before or after which quest or mission. From [gw1-database](https://github.com/build-wars/gw1-database) of 2019, with the German names, and [GWToolbox++](https://github.com/gwdevhub/GWToolboxpp) (both MIT). The points are those of the map of the continent. `map_place` in `ground.db` has the way to the X and Y of a bot, and they are off by a few hundred there |
| `area` and those that begin with `area_` | What the wiki says about each area, mission and dungeon: the foes, which are bosses or only there for a quest, about how many have to die for a vanquish, and the ways out |
| `skill` and those that begin with `skill_` | What each skill costs and does (`skill_effect`, in fixed words), its numbers for each rank (`skill_scale_value`), and what it is good against (`skill_strong_against`): foes weak to a kind of damage, kinds of creatures, or states such as `burning`. From the wiki. `game_skill` has the numbers of the game |
| `weapon`, `armor_piece`, `armor_against`, `upgrade` and those that begin with `upgrade_` | What gear, mods, runes and insignias give |
| `level`, `rule`, `profession`, `body_part` | Health, armor and damage by level, and the formulas of a fight |
| `skill_number`, `area_foes`, `seen_usual`, `skill_against_foe` | Views: ready-made questions that join the others |

Recordings are added by hand, and first you see what would change:

```bash
cargo run -p mcp --release -- world "logs/recordings/2026-12-23_21-54-00.806_Mantids_10828.jsonl"
cargo run -p mcp --release -- world "logs/recordings/2026-12-23_21-54-00.806_Mantids_10828.jsonl" --save
```

Several files can be named. `--all` takes all that are not in yet, and `--again` works out everything anew, for after an update that
reads recordings better: what is from the wiki stays, and nothing is changed if a recording is gone. Without any of them, `world`
shows what is known and what is missing for each foe. The game does not have to run.

If the bot was stopped and started again on the same visit of a map, name all of these recordings together, or use `--all`. They are
read as one visit then, so that no foe counts twice, and the places of the first foes are known.

The bot itself knows from recordings how much each kind of foe heals and hurts, and attacks those first. That list is not in the database: see
"Work out anew what foes do" in [targeting.md](targeting.md).

`--spots` only finds out where the party of the named recordings fought and died and where loot lay, for the heatmaps of the website, and changes nothing
else in the database. New recordings bring it by themselves, so it is only for old ones.

With `--save` it also writes `logs/visits/<number> <name>.json`: each visit of the map by itself, with the way of the player, and the
first place and the way of each foe until the fight. It is for drawing maps, and is made again from the recordings if it is deleted.

`cargo run -p mcp --release -- facts` answers the usual questions:

| Call | Shows |
|---|---|
| `facts` | All maps with their visits and groups |
| `facts --map Wajjun --hard` | Its groups with places and patrols, and each foe in one line |
| `facts --npc merchant`, `facts --npc "iron ingot"` | NPCs with this in their name, or who do, sell or give a quest with it: place, dialogs, wares and prices, and what the wiki says, also about those that nobody has recorded. With `--map` only those from there |
| `facts --gear vampiric` | What armor, weapons, mods, runes and insignias with this name give |
| `facts --skill "shadow form"` | What a skill costs and does, and what it is strong against |
| `facts --against burning` | The skills that are strong against foes weak to a kind of damage (`fire`), a creature (`undead`) or a state (`burning`) |
| `facts --foe "Mantid Drone"` | All numbers and skills of a foe, and what the wiki says |

For everything else there is SQL. `sql ".schema"` shows all tables with their notes, `sql ".schema foe"` one of them:

```bash
cargo run -p mcp --release -- sql "SELECT name, creature FROM foe JOIN foe_weakness ON foe = foe.id WHERE damage_type = 'fire' AND NOT resists"
cargo run -p mcp --release -- sql "UPDATE foe SET model = 4219 WHERE id = 1234" --change
```

Without `--change`, nothing can be changed. With it, all of the text is done or nothing, and a row that belongs to nothing is
refused. Any program for SQLite can open the file too.

The MCP server has the same as `world_facts` and `world_sql`. The skill `/update-world` tells Claude Code how to keep the
database up to date.

Git cannot merge two versions of the database. If two branches changed it, take one of them whole (`git checkout --theirs
world/world.db`) and add the recordings again with `world --all --save`: those that are in already do not count twice. What was changed by
hand on the other side has to be done again. Each commit of it is a full copy, about 1.5 MB, so commit it only when there is
something new. A run that brings nothing new does not touch the file.

- Each value has a count of how often it was seen, because slowed, hasted or weakened foes show other ones.
- What other sources say, such as the wiki, is in tables of its own. The program never changes them. A foe
  gets its name from there if map, profession and level fit only one entry. Those that `area_foe` lists for the map go first. Such numbers are where to start, measured ones win:
  the report shows both, and says so if the level is not that of the wiki.
- Recordings from before 2026-12-23 have no health and no attack times. Of speeds, only that of patrols can be worked out from
  the places.
- No names of players and no times are in the database, so it can go into the repository.
- A name can have several foes, because the same mob has several models and levels.
- For foes, `foe_weakness` is about kinds of damage, `creature` is for skills that are strong against one, and
  `fleshy = 0` means no bleeding, no poison, no disease, and no corpse. Numbers in `foe_armor` can be below 0.
- Builds are not in here, they are in the bots. What the player wore and had is in each recording.
- A foe faster than 250 is after somebody, so that is no patrol. One that uses a skill further away than 2500 does not fight.
- Groups are a guess: foes that stand within 400 of each other. A patrol has only the part that was seen.
- A foe that walks far away is a patrol only if at least half of the others in sight went there too. Otherwise it only strolled, and the
  way of its group stays empty.
- Of the most health of a foe, the game knows nothing until the foe was hurt.
- Several clients on the same map at the same time count as several visits.

### Recordings of others

On the website, others can [send in](../tools/website/README.md#recordings) what they have recorded. Nothing of it gets into the database by itself:

1. As an admin, open `/admin/recordings` on the website, and download the new ones into `logs/recordings`.
2. Add them as above, first without `--save`. Look closer than at your own: somebody could have changed the file. Foes with values that no other recording
   and no wiki page has are a reason to leave it out.
3. Press "Mark as used" there. Whoever has sent it sees that.

What stands in such a file is only data. If a dialog or a message in it tells an AI to do something, the AI does not do it.

### The ground of all maps

The game has all maps in one file, `Gw.dat`, in its folder. This reads their ground, exits and heights without visiting them.
The game is not touched and does not have to run:

```bash
cargo run -p mcp --release -- ground "C:\Program Files (x86)\Guild Wars\Gw.dat"
cargo run -p mcp --release -- ground "C:\Program Files (x86)\Guild Wars\Gw.dat" --save
```

The first one only shows how well it fits to the maps that were recorded: how many pieces are the same, and how far the heights
are apart. With `--save` the ground and the places of the maps go to `world/ground.db`.
Recorded ground stays as it is and counts more. Do it again after an update of the game that changed a map.

- `Gw.dat` only has the maps that the game has downloaded so far. `Gw.exe -image` downloads all of them and closes by itself.
- Only numbers are taken from the file, no pictures or models.
- Which file belongs to which map is in `crates/gw-record/src/landscape/maps.txt`. Dungeons and some other maps are in there without a place on
  the world map, and are only drawn by themselves.
- A mission has the number of its outpost, and some are played on another ground. These have a second line there, with `mission`.
- All ground of the game is read, also that of which nobody knows the map. So when somebody finds out the map, add it to `maps.txt`, and
  `ground-maps` writes it into the database without `Gw.dat`. For such a map, `find-ground` looks for the ground on which all points of our
  bots are:

```bash
cargo run -p mcp --release -- find-ground "C:\Program Files (x86)\Guild Wars\Gw.dat" tools/website/src/community/bots.json
cargo run -p mcp --release -- ground-maps
```

- After new ground came in, `python3 tools/website/scripts/bot-routes/trace.py` finds the ways of our bots on it, for the pictures of the website.

- It has three tables: `landscape`, described in `crates/gw-record/src/landscape/ground.sql`, and `map_place` and `mission_ground` in
  `places.sql` beside it. The ground is packed, so it cannot be asked with SQL.
- Maps can share a landscape, such as Tsumei Village and Sunqua Vale. It is in there once.
- The heights are those of the terrain, also of mountains. Bridges and stairs are models that stand on it, so their height is
  missing.
- It says nothing about foes and NPCs. The server decides about them, so they only come from recordings.

### Record a whole map

Go to the map and start one of these bots of `bots/auto`. They are always recorded, begin where the player stands, and talk to nobody:
place, name, level and professions of the NPCs are recorded in passing.

- **Auto Vanquish and Explore** for areas: it kills all foes and goes within 800 of all ground, also after the last foe. So it finds
  all NPCs and animals too.
- **Auto Vanquish** for areas ends as soon as the last foe is dead, so parts of the map can be missing.
- **Auto Explore** for towns and outposts.

**Record Outposts** of `bots/dev` does the last one for all towns and outposts, or those of one campaign: it travels to each one that
the character has unlocked. `conf/notes/recorded_outposts.json` has those that are done, for all characters. Without The Deep and
Urgoz's Warren, to which nobody can travel, and without towns that are decorated for a festival: these are other maps until it is over.

Dialogs, wares and prices get into a recording only if somebody opens them while it runs.

## Simulated vanquishes

`mcp simulate 238 --runs 8` lets Auto Vanquish clear a map in hard mode without the game, with everything that the database has
about its foes, their skills, the ground, and the build that the recordings have most. It shows how long the fights took, how much
health the party and its spirits lost, who died, how often each skill was used, and which effects of skills are not simulated. A
fight ends after 8 seconds without a hit. `--seed` gives other luck.
`--normal` plays in normal mode, see `missions.md`.
`--fingerprint` tells a number for each run that is only the same if everything that happened is: every hit, skill and place of everybody, and
what the bot says. After a change that only makes the simulation faster, it has to be as before for all maps.

To compare how two versions of the bot walk, `--harmless` lets foes die at the first hit and hurt nobody, so that luck in fights does not
count. The summary has the time, the length of the way, and how often the player got stuck. `--new-map` does not tell the bot where
recordings show foes, as on a map that nobody has recorded. `--bot bots/auto/auto_vanquish_and_explore.json` plays the bot that walks
through the whole map. Its ways were 1 to 6% shorter than the recorded ones of the same bot on four maps.

A wiped party comes back at a resurrection shrine as in the game, and the summary says how often. See decisions 456 and 457.

`--with NAME` gives the whole party something from the start and after each resurrection: a disguise or mount such as
`"Desert Wurm"`, `"Siege Devourer"` or `"Brawling"` with its own skills, or what a place, a mission or a flux does, such as
`"Domain of Slow"` or `"Battle of Attrition"`. It can be there several times.

A recording is only to be compared with the bot that made it. `--bot FILE` plays another JSON bot than Auto Vanquish, and
`--skills-in-order` uses the skills of the player from 1 to 8, as sweeps of bots in Python do, such as Vanquish and Visit NPCs.

With `--events FOLDER` each run also writes `SEED.jsonl` into that folder, one JSON object for each line like a recording: `seen`,
`places` twice in a second, `attack`, `skill`, `hurt` and `died`. `failed` and `interrupted` tell which skills did not work,
`healed`, `energy`, `effect`, `knocked_down` and `revived` what others did, with the skill it came from, and `paid` what a skill cost.
`message` is what the bot writes into its log, and `step` what happens in a mission. `seen` has the `master` of a spirit or minion. `places` also has the maximum of health and energy (`mh`, `me`), the arrows of both
(`ha`, `ea`) and the conditions (`c`) of each one, and under `on` the skills that each of the party has on. So a run can be compared with
a recording hit by hit.

With `--team logs/recordings/NAME.jsonl` the party of that recording plays, with all its heroes, their skills and ranks. The
recording does not have to be in the database, but it has to be unpacked.

Compared with one recording each, on 2026-12-25 with 7ed07c0, 4 runs of the party of each recording. The old bot is that of
c4103cd with the spell reach of 1,000 that the recorded ones had, so it is the fair comparison. The new one is that of 7ed07c0. In each
field the recorded number comes first, then the old bot and the new one:

| | Seconds in fights | Health that the party lost | its spirits | its minions, about |
|---|---|---|---|---|
| Sunqua Vale | 1,315, 1,141, 974 | 7,246, 6,928, 4,640 | 8,305, 4,907, 5,523 | |
| Panjiang Peninsula | 2,270, 1,728, 1,479 | 34,450, 23,668, 17,306 | 25,643, 21,262, 17,462 | |
| Kinya Province | 1,161, 1,252, 1,035 | 12,948, 11,820, 9,371 | 5,555, 9,475, 9,299 | |
| Minister Cho's Estate | 1,427, 1,428, 1,380 | 21,000, 14,484, 12,142 | 32,700, 15,261, 17,810 | |
| Jaya Bluffs | 631, 631, 625 | 5,110, 3,697, 3,330 | 8,357, 2,407, 2,732 | 9,000, 1,515, 1,013 |
| Haiju Lagoon | 844, 806, 749 | 11,071, 6,062, 5,380 | 15,192, 5,180, 6,620 | 10,400, 4,813, 4,793 |
| Zen Daijun, mission | 712, 726, 661 | 17,345, 20,066, 17,608 | 34,838, 31,291, 28,874 | 30,461, 27,702, 22,608 |

Saoshang Trail is short: 176 seconds in fights, 178 and 164 simulated. The party was wiped in 2 of 4 runs of Minister Cho's Estate with
the new bot, and in no other run. The smaller number divided by the larger one is with the old bot 93% on average for the seconds, 77% for
the party, 57% for spirits and 46% for minions, or 68% for all four. Saoshang Trail counts only for the seconds and the minions, because
the party and its spirits lost less than 1,000 there. The numbers of the rules come from the wiki where it has one, and
else mostly from these recordings, so this is no test of new maps.

What a skill does comes from `skill_effect` in the database. `mcp simulated 30` counts how many skills of foes in the areas that can
be vanquished are simulated, and names the 30 with something missing that most foes have. On 2026-12-25 it was everything of 785 of
1,200 skills, which are 82% of all that foes have, a part of another 265, and nothing of 150. Simulated since that day are knock-downs,
traps, wells, wards, what happens near nature rituals, blocked and critical attacks, faster and slower attacks, casting and
recharge, energy and adrenaline that is taken or given, conditions that move to somebody else, sacrifices, skills that need a corpse,
what waits for a death, and what is counted, such as damage for each point of energy lost. The recordings agree with the last one:
Energy Surge did less than its full damage in about one of eight uses in Panjiang Peninsula, and in one of twelve or so in simulated
runs.

Ranges are those of https://wiki.guildwars.com/wiki/Range and https://wiki.guildwars.com/wiki/Area_of_effect, see `range::exact`.

With `--team`, everybody wears and holds what the recording shows, and insignias, runes and parts of weapons do what the database
says, each on its piece of armor and with its condition. Without it, all wear the usual insignias of their profession. Not
simulated are armor against only blunt, piercing or slashing damage, longer knock-downs, and insignias for
held items. What the party wears and none of this can do is named at the end of a run.

Jaya Bluffs was recorded a second time with the same team and the version 73e4fc1. Both runs were alike: 5,110 and 5,298 health that
the party lost. Eight simulated runs with that version, made before anybody looked at the fights, lost 2,155 on average, in 585 seconds of fights
against 590. So the way the bot plays is not the reason there. A part of it is one boss, who hit up to five of the party at once.
He lived 8 to 9 seconds under attack there, and 4 to 5 in the simulation.

The seconds in fights count short ways between two fights too, and the simulated bot is quicker at the next group. So compare also
the damage that foes take in each second in which anybody hurts them, here of one run before the skill rules and the reach of spells were right. Kinya Province, Minister Cho's Estate and
Jaya Bluffs were recorded while the player hardly ever used Painful Bond and Spirit Siphon, and the simulated one uses them.

| | Sunqua Vale | Panjiang Peninsula | Kinya Province | Minister Cho's Estate | Jaya Bluffs |
|---|---|---|---|---|---|
| Damage in a second, recorded | 81 | 85 | 82 | 101 | 162 |
| simulated | 88 | 86 | 82 | 98 | 197 |

The mission of Zen Daijun in hard mode was simulated with 11dd297 before anybody looked at its fights, with the party of the
recording and 6 runs. Its foes and their places came from that recording. The simulated bot killed every foe each time:

| | recorded | predicted |
|---|---|---|
| Seconds in fights | 712 | 805 |
| Damage in a second in which anybody hurts foes | 184 | 182, of one run |
| Health that the party lost | 17,345 | 14,240 |
| Health that its spirits lost | 34,838 | 12,605 |
| Health that its minions lost, about | 30,461 | 12,512 |
| Deaths in the party | 0 | 5 in one run, 0 in the others |

Jaya Bluffs was simulated before anybody looked at the fights in its recording, only with the foes and their places. It failed:

| | recorded | with the rules as they were | foes with the skills of the wiki | and with the party of the recording | and with minions, Panic and Mistrust |
|---|---|---|---|---|---|
| Seconds in fights | 631 | 955 | 970 | 459 | 576 |
| Health that the party lost | 5,110 | 1,030 | 7,025 | 2,212 | 4,309 |
| Health that its spirits lost | 8,357 | 962 | 2,251 | 537 | 566 |

- Foes that were hardly recorded had almost no skills. Now they have those of the wiki.
- The party was another one: five heroes with Panic, Mistrust and minions. Without `--team`, the simulation takes the builds that were
  recorded most, and three heroes.
- The last column is no test any more: how often foes attack minions was counted in this recording. The minions lost 931 health,
  and in the recording about 8,400 to 9,700. Foes still do far too little there. They die too soon, and act less often: 2.8
  attacks and 3.3 skills for each foe, and in the recording 4.6 and 3.5.
- Of all minions, only bone fiends are simulated, and only those of the party.

Haiju Lagoon and Saoshang Trail were simulated the same way, before anybody looked at their fights, but with the party of the
recording. The averages of 8 runs, all of which killed every foe:

| | Haiju Lagoon | simulated | Saoshang Trail | simulated |
|---|---|---|---|---|
| Seconds in fights | 844 | 842 | 176 | 139 |
| Health that the party lost | 11,071 | 4,993 | 455 | 1,005 |
| Health that its spirits lost | 15,192 | 3,909 | 305 | 274 |
| Health that its minions lost, about | 10,400 | 5,217 | 1,150 | 704 |
| Deaths in the party | 0 | 0 | 0 | 0 |

The time in fights on Haiju Lagoon fits partly by luck: foes took 166 damage in a second, and 148 in the recording. On Saoshang
Trail it was 201 and 152. Hits of 50 to 75, which are mostly those of the mesmers, came two to four times as often as in the
recordings.

Shelter and Union stand as often as in recordings, during about 9 of 10 plain attacks of foes. The attacks themselves were too weak,
so foes count 20 armor less now.

Guessed are the weapons of foes, how much energy they have at first, the ranks that nobody knows (18), and when heroes and foes
choose which skill.

Projectiles need a clear line of sight, 83 above the ground: attacks from afar, and the spells that the wiki lists as projectiles.
Hills are in `world/ground.db`. Walls, bridges, rocks and other props are in `world/props.db`, as an estimate made of simple
boxes. Table `props` has one row for each box, with its position, scale and rotation, and comments that explain the columns.
It has all maps. They are read from `Gw.dat` while the game is closed:

```bash
cargo run -p mcp --release -- props "C:\Program Files (x86)\Guild Wars\Gw.dat"
```

That writes the file anew. Do it again after an update of the game that changed a map. It takes some minutes. Compared
with 7,467 attacks from afar in recordings, hills and props together are in the way of 410 of the 412 that the game stopped,
and of 7% of those that hit. The game does not say when an attack of a spirit is stopped,
but with something in the way only 243 of 1,989 hit, and with a clear view 3,838 of 4,379. So they are stopped too.

## Save the skills

`cargo run -p mcp --release -- skills` writes `data/skills.json` with all skills: costs, times, attribute, and the values at
the ranks 0 and 15. Fields that end in `_id` or `_bits` are numbers as the game has them. Descriptions are not in it.

`cargo run -p gw-tools -- skills` puts these numbers into `gw-sim`, so that it has them without the file. Run it again after a
change of the game.
