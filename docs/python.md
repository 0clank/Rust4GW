# Python bots

A bot that has to make its own decisions is a Python script next to its JSON file. Everything else is better written in JSON:
see `bot-format.md`. The first one is `bots/farms/minotaurs.py`.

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
- `max_duration` in the JSON file ends a run that takes too long. Without it, that is twice `duration`.
- Other Python files next to the script can be imported.
- Each run starts the script anew. Nothing is kept from the last one.
- Consumables of `use` are used and renewed by the functions of `gw.move` and `gw.fight`, outside of outposts.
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
`"MOUNT_QINKAI"`, or an ID. Heroes are numbers from 1 to 7 in party order, skill slots are numbers from 1 to 8.
`crates/gw-python/gw.pyi` has all arguments. Copy it next to your scripts, and your editor shows them while you type.

| `gw` | |
|---|---|
| `sleep(seconds)`, `sleep_about(seconds)` | Wait. The second one takes up to 20 % more or less |
| `wait_until(what, timeout, done)` | Asks `done()` until it says yes. Raises `Timeout` |
| `now()`, `time_left()` | Clock of the game, and time until the run is given up |
| `check_stop()` | Only raises `Stopped` if the user has pressed stop |
| `step(number, total, name)` | Shows how far the run is |
| `debug(text)`, `info(text)`, `warn(text)`, `error(text)` | Write to the log |
| `ADJACENT` 156, `NEARBY` 240, `AREA` 312, `EARSHOT` 1000, `SPELLCAST` 1085, `LONGBOW` 1250, `SPIRIT` 2500, `COMPASS` 5000 | Distances |
| `Position(x, y)` | `x`, `y`, `distance_to(point)`, `towards(angle, distance)` |

| `gw.move` | |
|---|---|
| `move_to(to)` | Walks to a point in a straight line, without fighting |
| `follow(path)` | The same for several points. Ends early at the first one that is not reached |
| `walk_and_fight(to)` | Walks in a straight line and kills the foes that come close, with the skills from 1 to 8. Picks up items and opens chests |
| `go_to(to, fight=True)` | Finds the way to a far point around walls |
| `start(to)`, `cancel()` | Start to walk, and stop walking or using a skill. Do not wait |

| `gw.fight` | |
|---|---|
| `kill_foes()` | Kills the foes around the player, with the skills from 1 to 8, and picks up items |

`walk_and_fight` and `kill_foes` take the options of `fight` in the JSON file: `range`, `timeout`, `chase`, `call_target`,
`flag_heroes`, `approach_first`, `loot` and `chests`. What you leave out is as in that file. All functions for walking and fighting give back a
`gw.Ended`: `DONE`, `TIME_LIMIT`, `MAP_CHANGED` or `PARTY_WIPED`.

| `gw.agents` | |
|---|---|
| `player()`, `agent(id)`, `all()` | The own character, any agent (`None` if it is gone), and everyone the compass shows |
| `foes(range, around)`, `foes_in_range(range, around)` | Living foes without spirits, the nearest first, and their number |
| `target()`, `change_target(agent)` | The target of the player |
| `call_target(agent)`, `attack(agent)` | Show a target to the heroes, and attack it |

An `Agent` has `id`, `kind`, `allegiance`, `model`, `position`, `health` (0 to 1), `energy` (points), `skill`, `is_dead`,
`is_moving`, `is_casting`, `is_knocked_down`, `is_boss`, `is_spirit` and `distance_to(point)`.

| `gw.skills` | |
|---|---|
| `use_skill(slot, target)` | Uses a skill of the player and waits until it is done. `False` if it was not ready, or was not seen to be used. That cannot be seen for skills without a recharge time |
| `is_recharged(slot, hero)`, `skillbar(hero)` | Of the player, or of a hero. A `Slot` has `skill`, `is_recharged`, `adrenaline` and `is_disabled` |

| `gw.party` | |
|---|---|
| `size()`, `check_party_size(size)` | Everyone with the player. The second one raises `Error` if the party has another size |
| `heroes()` | Each `Hero` has `number`, `name` and `agent` |
| `is_hard_mode()`, `is_party_wiped()` | |
| `flag_hero(hero, at)`, `unflag_hero(hero)` | Send a hero to a point, and call it back |
| `set_behaviour(hero, behaviour)` | `"fight"`, `"guard"` or `"avoid"` |
| `switch_skills(hero, slots, on)` | Whether a hero uses skills by itself |
| `change_weapon_set(set)` | 1 to 4 |

| `gw.map` | |
|---|---|
| `id()`, `name()`, `is_on(map)`, `is_outpost()`, `is_explorable()` | Where the player is |
| `wait_for_map(map)` | Waits until it has loaded |
| `vanquish()`, `check_vanquished()` | Foes killed and left. The second one raises `Error` if there are some left |

| `gw.travel` | |
|---|---|
| `travel_to(outpost)` | In the district that the user has chosen |
| `exit_to(at, map)` | Walks through an exit. The player should be close to it already |
| `resign_and_return()` | Gives up and returns to the outpost |

| `gw.npc` | |
|---|---|
| `talk(at, model, dialogs)` | Goes to an NPC and gives these answers |
| `answer(dialogs)` | Gives answers in the open dialog |
| `take_blessing(at, faction)` | `"luxon"` or `"kurzick"` |

If a hero of the JSON file does not join, the ones after it move up: ask `heroes()` who is where.

Not there yet: reading the inventory, enchantments and other effects, and using skills of heroes. A bot file with `variants` is
not started.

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

## Building the program

Python bots are played by a program of its own, `gw-python`. The window looks for it in its own folder. Without it, Python bots
are shown but cannot be started, and everything else works. `cargo build` leaves it out, so nothing else needs Python.

On Windows, Python is not needed to build it either:

```powershell
$env:PYO3_NO_PYTHON = "1"
cargo build --release -p rust4gw
cargo build --release -p gw-python --features interpreter
```

Build the two separately, as here: then nothing of Python can get into the window.

To run it, Python 3.13 or newer (64 bit) has to be found. To ship it, so that the user installs nothing:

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
