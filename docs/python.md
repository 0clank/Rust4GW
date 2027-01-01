# Python bots

A bot that has to make its own decisions is a Python script next to its JSON file. Everything else is better written in JSON:
see `bot-format.md`. `bots/farms/minotaurs.py` is a simple one that lets the party fight. `drake_flesh.py` and `dragon_moss.py`
next to it use each skill at its moment, also those of a hero. `mantids.json` does the same without a script, so it can be simulated.

**A script can do anything on your computer that you can do.** Only run scripts from people you trust.

## A small bot

`bots/farms/example.json` says what the bot needs, and names the script:

```json
{
	"format": "BotsHub bot",
	"version": 1,
	"name": "Example",
	"category": "Farms",
	"duration": 5,
	"start": "ASPENWOOD_GATE_LUXON",
	"mode": "user",
	"party": {"team": "keep"},
	"fight": {"range": 1500, "chests": false},
	"use": {"summoning_stone": "allowed"},
	"script": "example.py"
}
```

`example.py` has a function `run(gw)`. It is called once for each run:

```python
import gw
from gw import EARSHOT

PATH = [(-4268, 11628), (-5300, 13300)]

def run(gw):
    gw.move.follow(PATH)
    gw.travel.exit_to((-5493, 13712), "MOUNT_QINKAI")
    gw.move.walk_and_fight((-11400, -9000))
    while gw.agents.foes_in_range(EARSHOT) > 0:
        foe = gw.agents.foes(EARSHOT)[0]
        if not gw.skills.use_skill(1, foe):
            gw.sleep(0.25)
```

- Before `run`, everything in the JSON file is done as for a JSON bot: travel to `start`, mode, party, build, title, gold,
  faction points. The run does not begin if the profession is wrong, or if required items or free slots are missing. After it, the player goes back to `start`, also when the run
  has failed.
- The run has failed if an exception leaves `run`. The log then names the file and the line.
- With `"start": "here"` the script begins where the player stands, and nobody travels before or after it.
- `max_duration` in the JSON file ends a run that takes too long. Without it, that is twice `duration`.
- Other Python files next to the script can be imported. `bots/missions/dungeon.py` is one: it has what dungeon bots need after a
  wipe, and for quests, keys and doors. `realm.py` there has the way into the Fissure of Woe and the Underworld, for free or
  with a scroll, and what both need for quests and for staying alive. `bots/farms/spirit_boss.py` has what Brightclaw and Wingstorm share: the
  way with a hero who makes faster, and finding a boss and his loot. `bots/runs/support.py` has what chest runs share: looking for lockpicks, heroes who heal
  from the entrance, and getting free. `bots/titles/title_tour.py` goes from map to map by itself: it reads what is left to do,
  learns where exits lead, and keeps that in notes. `bots/farms/nicholas_farms.py` finds the best farm for an item in `world/world.db`, and
  `nicholas_weeks.py` has what Nicholas the Traveler wants in each week.
- **`STAY_IN = "URGOZS_WARREN"`** at the top of a script is for an outpost to which nobody can travel, so that the script has to
  get there from `start`, for example with a scroll. If the player is in that outpost already, or in the area behind it with the same ID,
  the run begins there instead of at `start`, and party, mode and build are set up there. It begins at `start` all the same when
  faction points have to be handed in, or when the bags had to be cleared in another town. `bots/farms/zodiac.py` is an example.
- Each run starts the script anew. Nothing is kept from the last one, except what it saves with `gw.notes`.
- Consumables of `use` are used and renewed by the functions of `gw.move` and `gw.fight`, outside of outposts.
  So are Heroes' Trifectas, feasts and scouting items that the user permits in the settings: the script need not ask for them.
- What the script prints goes to the log.

## Rules

- **Use the game only on the thread that called `run`.** Other threads of the script stand still while a function of `gw` works.
- **Never catch `gw.RunOver`**, and so write `except Exception` or better, never a bare `except:`. It means that the user pressed
  stop, the game is gone or the time is up. Every later call raises it again, and a script that goes on for more than
  5 seconds after stop is ended by force.
- **Long calculations call `gw.check_stop()`** now and then. All other functions check it by themselves.
- **Look at what `Ended` says** if it matters. `walk_and_fight` does not fail because the time was over.
- An `Agent`, a `Slot` and a `Hero` are as they were when they were read. Ask again to see what has changed.
- When the user takes over, the next command waits until the user lets the bot go on. Reading goes on.

## Functions

Times are in seconds. A point is a `Position`, an `Agent` or a pair `(x, y)`. A map is a name as in the bot files, such as
`"MOUNT_QINKAI"`, or an ID. Items and skills are a
name or an ID too. Skill slots are numbers from 1 to 8.

**Heroes are numbers from 1 to 7: their places in the list `heroes` of the JSON file.** Hero 3 stays hero 3 if hero 2 does not
join. An order to a hero that is not there does nothing, its skills are never ready and it has no effects. Only `skillbar` raises
`Error` for it. `heroes()` has only those that are there. If the file has no heroes of its own (`team` is `"keep"` or
`"user"`), the numbers are the places in the party.

`crates/gw-python/gw.pyi` has all arguments. Copy it next to your scripts, and your editor shows them while you type.

| `gw` | |
|---|---|
| `sleep(seconds)`, `sleep_about(seconds)` | Wait. The second one takes up to 20 % more or less |
| `wait_until(what, timeout, done, alive=False)` | Asks `done()` until it says yes. Raises `Timeout`, and with `alive=True` `Error` if the player dies |
| `now()`, `time_left()` | Clock of the game, and time until the run is given up |
| `variant()` | Name of the variant that the user has chosen in the window, `None` for the bot as it is. For variants that only differ in the script |
| `check_stop()` | Only raises `Stopped` if the user has pressed stop |
| `step(number, total, name)` | Shows how far the run is |
| `debug(text)`, `info(text)`, `warn(text)`, `error(text)` | Write to the log |
| `ADJACENT` 156, `NEARBY` 240, `AREA` 312, `EARSHOT` 1000, `SPELLCAST` 1085, `LONGBOW` 1250, `SPIRIT` 2500, `COMPASS` 5000 | Distances of the original. Skills and fights go by those of the wiki, which are a little longer |
| `Position(x, y)` | `x`, `y`, `distance_to(point)`, `towards(angle, distance)` |

| `gw.move` | |
|---|---|
| `move_to(to)` | Walks to a point in a straight line, without fighting |
| `follow(path)` | The same for several points. Ends early at the first one that is not reached |
| `walk_and_fight(to)` | Walks in a straight line and kills the foes that come close, with the skills from 1 to 8. Picks up items and opens chests |
| `go_to(to, fight=True, until=None)` | Finds the way to a far point around walls |
| `run_to(to, while_running=None)` | Runs past all foes. Calls your function before each step, for example to keep a skill for speed up. `False` if something is in the way. Raises `Error` if the player dies |
| `run_through(to, while_running, free_with, charge_with)` | The same through a crowd of foes, as close as 240. When they are in the way it tries other directions, then `unstick()`, and then a skill: `free_with` on the player, such as Heart of Shadow, or `charge_with` on the foe furthest away, such as Death's Charge |
| `unstick()` | Sends `/stuck`, but only if the player stands still, no foe is nearer than 240 and the last one is more than 10 seconds ago. Too many of them can get an account banned. The first call only starts to count the seconds |
| `approach(agent, distance)`, `aggro(foe)` | Go close to an agent, and run towards a foe until it has noticed the player |
| `follow_player(player)` | Walks behind another player of the party until the next command. Does not wait |
| `start(to)`, `cancel()` | Start to walk, and stop walking or using a skill. Do not wait |

| `gw.fight` | |
|---|---|
| `kill_foes()` | Kills the foes around the player, with the skills from 1 to 8, and picks up items |
| `sweep(first=(), hunt=True, cover=None)` | Searches the whole map as the action `sweep` does, see `bot-format.md`, but goes to the points of `first` before that. Ground closer than `cover` counts as seen. If `until` has ended it, the next call on this map goes on from there: it remembers what was seen and what is left of `first` |

`walk_and_fight`, `kill_foes` and `sweep` take the options of `fight` in the JSON file: `range`, `timeout`, `chase`, `call_target`,
`flag_heroes`, `approach_first`, `loot` and `chests`. What you leave out is as in that file, and `lead_out` always is. `leave` and `also` are as for
`gw.items.pick_up_items`. With `until=` they also take a
function of yours that is asked during and after each skill, and again and again on the way: once it says yes, they end at once as
`DONE`. All functions for walking and fighting give back a
`gw.Ended`: `DONE`, `TIME_LIMIT`, `MAP_CHANGED` or `PARTY_WIPED`.

| `gw.agents` | |
|---|---|
| `player()`, `agent(id)`, `all()` | The own character, any agent (`None` if it is gone), and everyone the compass shows |
| `foes(range, around)`, `foes_in_range(range, around)` | Living foes without spirits, the nearest first, and their number |
| `middle_of_foes(around, range)` | Middle of the group of foes nearest to a point, `None` without foes |
| `check_alive()` | Raises `Error` if the player is dead |
| `target()`, `change_target(agent)` | The target of the player |
| `call_target(agent)`, `attack(agent)` | Show a target to the heroes, and attack it |

An `Agent` has `id`, `kind`, `allegiance`, `model`, `profession`, `level`, `position`, `health` (0 to 1), `health_points` (`None`
until its health has changed once in sight), `energy` (points), `max_energy`, `skill`, `is_dead`, `is_moving`, `is_casting`,
`is_knocked_down`, `is_hexed`, `is_enchanted`, `has_condition`, `is_boss`, `is_fighting` (a foe that has noticed somebody),
`is_spirit` and `distance_to(point)`.

| `gw.skills` | |
|---|---|
| `use_skill(slot, target)` | Uses a skill of the player and waits until it is done. `False` if it was not ready, or was not seen to be used in the time it needs |
| `start_skill(slot, target)` | Only tells the player, and goes on at once, so that the script can look after something else meanwhile. `False` if the skill was not recharged or there was not enough energy. Look later whether it was used |
| `use_when_recharged(slot, target)` | Waits until the skill is recharged and uses it at once. Raises `Error` if the player dies, and `Timeout` after 60 seconds |
| `use_skill_with(slot, other, delay)` | Uses a skill, and another one while the first is still being cast, such as Deadly Paradox during Shadow Form |
| `force_skill(slot, target)` | Tries until the skill was used, also while there is not enough energy. Raises `Error` if the player dies, and `CommandLost` after 20 seconds |
| `use_hero_skill(hero, slot, target)` | The same as `use_skill` for a hero. Without a target the hero is the target |
| `start_hero_skill(hero, slot, target)` | Only tells the hero, and goes on at once |
| `has_effect(skill, hero)`, `effect_time_left(skill, hero)` | Enchantments, stances and other effects on the player or on a hero, and their seconds |
| `maintained(hero)` | Enchantments that the player or a hero keeps up, as pairs: ID of the skill, ID of the agent that has it |
| `drop_enchantment(skill, target)` | Ends one that the player keeps up on the target, which is the player if left out. `False` if there is none. Raises `CommandLost` if it stays |
| `is_recharged(slot, hero)`, `skillbar(hero)` | Of the player, or of a hero. A `Slot` has `skill`, `is_recharged`, `adrenaline` and `is_disabled` |

| `gw.party` | |
|---|---|
| `size()`, `check_party_size(size)` | Everyone with the player. The second one raises `Error` if the party has another size |
| `other_players()` | The other players of the party that are in sight. Only in explorable areas |
| `resign()` | Gives up, and does not wait. With other players, the party is defeated once all have done so |
| `heroes()` | Each `Hero` has `number`, `name` and `agent` |
| `is_hard_mode()`, `is_party_wiped()` | |
| `morale(hero)` | Of the player or of a hero, in percent. Below 0 it is a death penalty, down to -60 |
| `flag_hero(hero, at)`, `unflag_hero(hero)` | Send a hero to a point, and call it back |
| `flag_party(at)`, `call_all_back()` | The same for all heroes |
| `spread_heroes(distance)` | Sends each hero to a place of its own beside or behind the player, 260 away if left out |
| `set_behaviour(hero, behaviour)` | `"fight"`, `"guard"` or `"avoid"` |
| `switch_skills(hero, slots, on)` | Whether a hero uses skills by itself |
| `change_weapon_set(set)` | 1 to 4 |
| `show_title(title)` | A name as in the bot files, or `None` for no title |
| `title_points(title)` | Points of the character in a title, whether or not it is shown |
| `is_title_maxed(title)` | Whether the character has its last tier. The cartographer titles have only numbers: 1 Prophecies, 2 Factions, 18 Nightfall |

| `gw.map` | |
|---|---|
| `id()`, `name()`, `is_on(map)`, `is_outpost()`, `is_explorable()` | Where the player is |
| `wait_for_map(map)` | Waits until it has loaded |
| `wait_loaded()` | The same for whatever map it is. Skips cinematics |
| `vanquish()`, `check_vanquished()` | Foes killed and left. The second one raises `Error` if there are some left |

| `gw.travel` | |
|---|---|
| `travel_to(outpost)` | In the district that the user has chosen |
| `leave_outpost(way, map, back, resign=True)` | Walks out of an outpost, and around what is in the way. If the way to the exit is long, it comes back once, so that later runs begin at the exit. After the script, the party then resigns instead of travelling back, unless `resign` is `False`. `map` can be the outpost itself, if the area behind it has the same ID |
| `enter_mission(at, dialogs)` | Begins the mission of an outpost by talking to an NPC. After the script, the party resigns |
| `enter_challenge(map, timeout=60)` | Presses the button of the outpost that enters its challenge or mission, and waits until `map` has loaded. That can have the ID of the outpost, as Urgoz's Warren. Raises `CommandLost` if nothing happens in time, and does not try again. After the script, the party resigns, and comes back to the outpost where this was called |
| `prepare_town(hard_mode=None, free_slots=None)` | Gets ready in another town in the middle of a run, as before it: clears the bags if there are too few empty slots, sets the mode, and gets the team of the user that fits, or the heroes that were there at the beginning. Outside of an outpost it only looks after the bags, which can lead to a town |
| `find_exit(at, map=None)` | Finds the way out to the exit nearest to a point, for when only that is known, and gives the ID of the map behind it. Without `map` it can lead anywhere. With it, the party resigns after the script |
| `walk_to(map)` | Walks to another map, through all that lie between, and gives its ID. It fights on the way, picks up items and opens chests. If an exit cannot be reached, it looks for another way. Raises `Error` if none is known, as between two continents |
| `exit_to(at, map)` | Walks through an exit. The player should be close to it already |
| `take_exit(at)` | The same without knowing where it leads. Gives the ID of the map behind it |
| `resign_and_return()` | Gives up and returns to the outpost |

| `gw.world` | |
|---|---|
| `area(map)`, `areas()` | What the game knows about one map, or about all of them. That never changes |
| `outposts()` | All towns and outposts by campaign and region, from `crates/gw-data/src/outposts.txt`, whether or not the character can travel there |
| `vanquished()`, `unlocked()` | IDs of the areas that the character has vanquished, and of the outposts it can travel to |
| `missions(hard_mode=False, bonus=False)` | IDs of the missions it has done, or of those whose bonus it has |
| `to_uncover()` | The squares that can still be uncovered on the continent the player is on. Raises `Error` on one without a cartographer title |
| `squares_from_here()` | The squares that can be uncovered from the current map, also those that are already |
| `place_to_uncover(skip=())` | The nearest place on the current map from which something is left to uncover, and its square. `None` if there is none, or no way to it |
| `exits()` | Where the exits of the current map are. The game does not say where they lead |
| `way(start, to)` | The exits to go through one after the other to walk from one map to another, as `gw.travel.walk_to` does: for each the ID of its map, its place, the ID of the map behind it, and the exit there that leads back. Empty on the same map, `None` if no way is known |
| `on_world_map(at)` | A point of the current map as `(x, y)` on the world map. `None` if the map has no place there |

An `Outpost` has `id`, `id_today` (another one while the town is decorated for a festival), `name`, `kind` (`"town"`, `"outpost"`, or
`"mission"` for the outpost of a mission), `campaign` and `region`.

An `Area` has `id`, `name`, `kind`, `campaign`, `continent`, `party_limit`, `is_vanquishable`, `is_on_world_map`, `is_pvp`,
`rectangle` (left, top, right, bottom on the world map, or `None`) and `squares()`. A square of the world map is a pair
`(column, row)`. Standing in one uncovers it and the 8 around it. All squares come as sets, so that `area.squares() & gw.world.to_uncover()`
is what is left on a map. To uncover all of the current one:

```python
skip = set()
while place := gw.world.place_to_uncover(skip):
    at, square = place
    gw.move.go_to(at)
    gw.sleep(2)
    # Whatever is still covered now cannot be uncovered from there
    skip.add(square)
```

| `gw.notes` | |
|---|---|
| `load(name, default=None)` | What was saved under this name, by any script |
| `save(name, value)` | Saves lists, dicts, texts and numbers for later runs, up to 1 MB |

Notes are JSON files in `conf/notes`, one for each name, and can be changed by hand. `conf` never gets into the repository. The
simulated game has its own in `conf/notes/simulated`. All characters share them, so they are for what is true for everyone, such
as where an exit leads. What a character has done is read from the game. **Never put the name of a character into one.** If two
clients save the same note at the same time, the last one counts.

| `gw.items` | |
|---|---|
| `count_carried(item)`, `free_slots()` | In the bags of the character |
| `gold()` | Gold that the character carries, without the storage chest |
| `stored_gold()` | Gold in the storage chest |
| `buy_material(material, amount, gold)` | **Spends the user's gold**, as the action `buy` does: buys from the trader of the town until the character has `amount` pieces, for `gold` at most. Gives how many were bought. Raises `Refused` if only the user can help |
| `take_from_storage(material, amount)` | Takes a material out of the storage chest until the character has this many. They come in stacks, so there can be some more. Gives how many came |
| `use_item(item)` | Uses one piece. `False` if there is none |
| `ask_for_bonus_items()` | Sends `/bonus`, and does not wait. Nothing comes if the account has none |
| `use_consumables()` | Uses the consumables of `use` that are due. Only needed if the script walks with `gw.move.start` alone |
| `save_consumables(names)` | Saves `"conset"` and `"summoning_stone"` of `use` for later. They are not used until this is called again without them, as `save_consumables([])` |
| `raise_morale()` | Uses items against the death penalty until nobody has one, if `use` has `"morale"` and the user permits it. `False` if somebody still has one |
| `use_powerstone()` | Uses a Powerstone of Courage under the same conditions. It revives the party and takes away its death penalty. `False` if none was used |
| `pick_up_dungeon_keys()` | Picks up the keys in sight, whatever the loot settings say. `True` if the character carries a key then that is no lockpick |
| `use_object(at, times=1)` | Goes to the lever, door or other object nearest to a point and uses it. Raises `Error` if nothing is there. `times=3` uses it three times, a second apart, so that a lost command does not matter |
| `drop_bundle()` | Puts down what the player carries in both hands |
| `equip(item, set)` | Changes to weapon set 1 to 4 and puts an item into it, if it is not there yet. `False` if there is none |
| `pick_up_items(range, while_walking, leave, also)` | Picks up now what the user's loot settings want, whatever `loot` says in the JSON file. Calls your function before each step, for example to stay alive. `leave=["green"]` leaves items of a rarity, `also=["MAP_PIECE_TL"]` picks them up in any case |
| `on_ground(item)`, `pick_up(agent)` | Items on the ground, and pick up one of them whatever the settings say |
| `open_chests(range, while_walking, leave, also)` | Opens the chests this far away. One that is behind something is tried again the next time, three times at most |
| `chests(range, around)` | The chests this far away that are still closed, the nearest first |

| `gw.npc` | |
|---|---|
| `talk(at, model, dialogs)` | Goes to an NPC and gives these answers, each by its text, such as `"I have a few questions."`, or its number. Of a text, a part is enough that only one answer has. Raises `Error` if a text is not offered |
| `kneel()` | Kneels, so that the champion of a god appears in front of its statue |
| `answer(dialogs)` | The same in the open dialog. Texts need `watch_dialogs()` before the NPC was talked to |
| `watch_dialogs()`, `offers()` | After the first one, the second one gives the answers that the open dialog offers, as pairs of number and text, for when the source does not name the number. The text is `None` if it is not known |
| `open(npc)`, `dialog()` | Goes to an NPC given as an agent. Then the ID of the NPC, its text and what it offers, once all of it is there. `None` without a dialog |
| `name(npc)`, `ask_prices(npc)` | The name, `None` until the game has told it. The prices of all wares of a trader, for the recording: it buys nothing, and says `False` if it is no trader. Both need `watch_dialogs()` first |
| `take_blessing(at, faction)` | `"luxon"` or `"kurzick"` |
| `take_title_blessing(at, title)` | The blessing that brings points for a title such as `"norn"`. Does nothing from 160,000 points on |

| `gw.quests` | |
|---|---|
| `is_in_log(quest)`, `has_reward(quest)` | A quest is a name such as `"MISSING_DAUGHTER"` or `"Missing Daughter"`, or an ID |
| `take(quest)`, `take_reward(quest)` | From the NPC whose dialog is open, so after `gw.npc.talk`. `take` does nothing if the quest is in the log already. `take_reward` raises `Error` if there is no reward yet |
| `abandon(quest)` | Works anywhere. `False` if the quest is not in the log |

Not there yet: identifying, salvaging and selling single items from inside a script. Writing into the chat is left out on purpose.
The bags are cleared before a run and by `gw.travel.prepare_town`, if the user permits it.

## Exceptions

| Class | Means |
|---|---|
| `Error` | Something went wrong in the game. All of these up to `Interrupted` are one too |
| `Timeout` | Something did not happen in time |
| `CommandLost` | The game did not do what it was told |
| `PartyWiped` | The player is dead and nobody left can revive |
| `NotLoaded`, `Unreadable` | Nothing could be read for 10 seconds |
| `Interrupted` | The map changed while the user played |
| `RunOver`: `Stopped`, `GameClosed`, `TimeUp` | The run is over. Do not catch it |
| `Refused` | For you to raise, as in `raise gw.Refused("there are no lockpicks")`: the user has to do something first. The run ends at once and is not repeated. Raise it before leaving the outpost |

## Building the program

Python bots are played by a program of its own, `gw-python`. The window looks for it in its own folder. Without it, Python bots
are shown but cannot be started, and everything else works. `cargo build` leaves it out, so nothing else needs Python.

On Windows, Python is not needed to build it either:

```powershell
$env:PYO3_NO_PYTHON = "1"
cargo build --release -p bot
cargo build --release -p gw-python --features interpreter
```

Build the two separately, as here: then nothing of Python can get into the window.

To run it, Python 3.13 or newer (64 bit) has to be found. The zip of a release brings it, so that the user installs nothing: see
`release.md`. By hand:

1. Download the "Windows embeddable package (64-bit)" of Python 3.13 from python.org.
2. Unpack it into the folder that has `rust4gw.exe` and `gw-python.exe`. It brings `python3.dll`, `python313.dll`,
   `python313.zip` and `python313._pth`. The last one keeps it apart from any other Python on the computer.
3. The folder also needs `bots`.

On Linux, building needs Python 3.13 with its shared library, and no variable.

## Trying a script

The simulated game of the window will do. It has the outpost of Mount Qinkai and Augury Rock, with the areas behind them and a
party of six. It is a game of its own in the program, not the one that JSON bots play.

Tests of the program, which need Python:

```bash
cargo test -p gw-python --features interpreter
```

The window and the program exchange lines of JSON, see `crates/gw-python/src/lines.rs`.
