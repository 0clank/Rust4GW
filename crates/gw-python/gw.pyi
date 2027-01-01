"""Type hints for the module `gw` of Rust4GW, for the editor. Described in docs/python.md."""

from collections.abc import Callable, Iterable, Iterator, Sequence
from typing import Any, Final, Literal

# Wherever a point is needed
type _Point = Position | Agent | tuple[float, float] | Sequence[float]
# A name as in the bot files, or an ID
type _MapName = str | int
type _ItemName = str | int
type _QuestName = str | int
type _SkillName = str | int
# A square of the world map: column and row
type _Square = tuple[int, int]
type _Rarity = Literal["white", "gray", "blue", "purple", "gold", "green", "red"]
type _Behaviour = Literal["fight", "guard", "avoid"]

# Distances
ADJACENT: Final[float]
NEARBY: Final[float]
AREA: Final[float]
EARSHOT: Final[float]
SPELLCAST: Final[float]
LONGBOW: Final[float]
SPIRIT: Final[float]
COMPASS: Final[float]

class Error(Exception):
    """Something went wrong in the game. The text says what."""

class Timeout(Error):
    """Something did not happen in time."""

class CommandLost(Error):
    """The game did not do what it was told."""

class PartyWiped(Error):
    """The player is dead and nobody left can revive."""

class NotLoaded(Error):
    """No map is loaded."""

class Unreadable(Error):
    """A value could not be read."""

class Interrupted(Error):
    """The map changed while the user played."""

class RunOver(BaseException):
    """The run is over. Do not catch it: every other call raises it again."""

class Stopped(RunOver):
    """The user pressed stop."""

class GameClosed(RunOver):
    """The game client was closed."""

class Refused(RunOver):
    """For you to raise: the bot cannot play before the user has done something. The run ends where the player is, and is not
    repeated."""

class TimeUp(RunOver):
    """The run took longer than `max_duration` in the JSON file."""

def sleep(seconds: float) -> None:
    """Waits this many seconds."""

def sleep_about(seconds: float) -> None:
    """Waits about this many seconds: up to 20 % more or less."""

def wait_until(
    what: str, timeout: float, done: Callable[[], Any], interval: float = 0.25, alive: bool = False
) -> None:
    """Asks `done()` again and again until it says yes. Raises Timeout after `timeout` seconds; `what` is for its text. With
    `alive` it raises Error if the player dies."""

def now() -> float:
    """Seconds since any fixed moment, by the clock of the game."""

def time_left() -> float:
    """Seconds until the run is given up."""

def variant() -> str | None:
    """Name of the variant that the user has chosen in the window. None for the bot as it is."""

def check_stop() -> None:
    """Raises Stopped if the user has pressed stop. For long calculations, as all other functions do it too."""

def step(number: int, total: int, name: object) -> None:
    """Shows which step begins, counted from 1."""

def debug(text: object) -> None: ...
def info(text: object) -> None:
    """Writes to the log. print() does the same."""

def warn(text: object) -> None: ...
def error(text: object) -> None:
    """Writes an error to the log. The run goes on."""

class Position:
    """A point on the current map. `x, y = position` works too."""

    def __init__(self, x: float, y: float) -> None: ...
    @property
    def x(self) -> float: ...
    @property
    def y(self) -> float: ...
    def distance_to(self, other: _Point) -> float: ...
    def towards(self, angle: float, distance: float) -> Position:
        """The point this far away in a direction, given in radians."""

    def __iter__(self) -> Iterator[float]: ...

class Agent:
    """Someone or something on the map, as it was when it was read. Ask again to see what has changed."""

    @property
    def id(self) -> int: ...
    @property
    def kind(self) -> Literal["living", "static", "item", "other"]: ...
    @property
    def allegiance(self) -> Literal["team", "animal", "foe", "spirit", "minion", "npc", "other"]: ...
    @property
    def model(self) -> int:
        """The kind of a foe or NPC."""

    @property
    def profession(self) -> str | None:
        """The primary profession, such as "monk"."""

    @property
    def level(self) -> int: ...
    @property
    def position(self) -> Position: ...
    @property
    def health(self) -> float:
        """From 0 to 1."""

    @property
    def health_points(self) -> float | None:
        """Points of health. None until its health has changed once in sight of the player."""

    @property
    def energy(self) -> float:
        """Points of energy. Only of the player and the own heroes, 0 for others."""

    @property
    def max_energy(self) -> int:
        """The most points of energy it can have, with the weapons it holds. 0 as for `energy`."""

    @property
    def skill(self) -> int | None:
        """The skill being used."""

    @property
    def is_dead(self) -> bool: ...
    @property
    def is_moving(self) -> bool: ...
    @property
    def is_casting(self) -> bool: ...
    @property
    def is_knocked_down(self) -> bool: ...
    @property
    def is_hexed(self) -> bool:
        """There is a hex on it."""

    @property
    def is_enchanted(self) -> bool:
        """There is an enchantment on it."""

    @property
    def has_condition(self) -> bool:
        """It suffers from a condition, such as bleeding."""

    @property
    def is_boss(self) -> bool: ...
    @property
    def is_fighting(self) -> bool:
        """It is attacking, or ready to. A foe does so once it has noticed somebody."""

    @property
    def is_spirit(self) -> bool: ...
    def distance_to(self, other: _Point) -> float: ...

class Slot:
    """One place on a skill bar, as it was when it was read."""

    @property
    def skill(self) -> int | None: ...
    @property
    def is_recharged(self) -> bool: ...
    @property
    def adrenaline(self) -> int: ...
    @property
    def is_disabled(self) -> bool:
        """The hero does not use it by itself."""

class Hero:
    """A hero in the party."""

    @property
    def number(self) -> int:
        """The number by which the functions here know it: its place in the list of the JSON file, from 1. If the file has no
        list, its place in the party."""

    @property
    def name(self) -> str | None: ...
    @property
    def agent(self) -> int | None:
        """ID of its agent, for `gw.agents.agent`. None if it is not on the map."""

class Ended:
    """How a walk or a fight ended without failing."""

    DONE: Final[Ended]
    """The point was reached, or no foe is left."""
    TIME_LIMIT: Final[Ended]
    """Given up after the time limit."""
    MAP_CHANGED: Final[Ended]
    """The player is on another map."""
    PARTY_WIPED: Final[Ended]
    """The party was wiped in a fight on the way."""

class _Agents:
    @staticmethod
    def player() -> Agent:
        """The own character."""

    @staticmethod
    def check_alive() -> None:
        """Raises Error if the player is dead."""

    @staticmethod
    def agent(id: int | Agent) -> Agent | None:
        """The agent with this ID as it is now. None if it is gone."""

    @staticmethod
    def all() -> list[Agent]:
        """Everyone and everything the compass shows."""

    @staticmethod
    def foes(range: float | None = None, around: _Point | None = None) -> list[Agent]:
        """Living foes, the nearest first."""

    @staticmethod
    def foes_in_range(range: float, around: _Point | None = None) -> int:
        """Number of living foes this close."""

    @staticmethod
    def middle_of_foes(around: _Point, range: float = 312.0) -> Position | None:
        """The middle of the group that is nearest to a point: of the foe closest to it, and of all this close to that one.
        None without foes."""

    @staticmethod
    def target() -> Agent | None: ...
    @staticmethod
    def change_target(agent: int | Agent) -> None: ...
    @staticmethod
    def call_target(agent: int | Agent) -> None:
        """Shows the target to the party, so that the heroes attack it."""

    @staticmethod
    def attack(agent: int | Agent) -> None:
        """Begins to attack."""

class _Move:
    @staticmethod
    def move_to(to: _Point, precision: float = 100.0, timeout: float = 300.0) -> Ended:
        """Goes to a point in a straight line without fighting."""

    @staticmethod
    def follow(path: Sequence[_Point], precision: float = 100.0, timeout: float = 300.0) -> Ended:
        """Goes to several points one after the other without fighting. `timeout` is for each."""

    @staticmethod
    def walk_and_fight(
        to: _Point,
        *,
        range: float = ...,
        timeout: float = ...,
        chase: bool = ...,
        call_target: bool = ...,
        flag_heroes: bool = ...,
        approach_first: bool = ...,
        loot: bool = ...,
        chests: bool = ...,
        leave: Sequence[_Rarity] = ...,
        also: Sequence[_ItemName] = ...,
        until: Callable[[], Any] = ...,
    ) -> Ended:
        """Goes to a point in a straight line, kills the foes that come close, picks up items and opens chests. What is left out
        is as in the JSON file. `leave` and `also` are as for `gw.items.pick_up_items`. `until()` is asked before each step, and during and after each skill: once it says yes, this ends at once as
        `DONE`."""

    @staticmethod
    def go_to(
        to: _Point,
        fight: bool = True,
        failures: int = 6,
        timeout: float = 1200.0,
        until: Callable[[], Any] | None = None,
    ) -> Ended:
        """Goes to a far point and finds the way around walls. `until()` is asked on the way, and during and after each skill: once
        it says yes, this ends at once as `DONE`."""

    @staticmethod
    def run_to(
        to: _Point,
        precision: float = 100.0,
        while_running: Callable[[], Any] | None = None,
        timeout: float = 300.0,
    ) -> bool:
        """Goes to a point in a straight line past all foes. `while_running()` is called before each step, for example to use a
        skill that makes faster. False if something is in the way or the time is over. Raises Error if the player dies."""

    @staticmethod
    def run_through(
        to: _Point,
        while_running: Callable[[], Any] | None = None,
        free_with: int | None = None,
        timeout: float = 300.0,
        spread: float = 50.0,
        charge_with: int | None = None,
    ) -> bool:
        """Goes up to 240 close to a point through a crowd of foes. When they are in the way it tries other directions, and then
        `/stuck` as `unstick` and the skill `free_with` on the player, such as Heart of Shadow, or `charge_with` on the foe
        furthest away within casting range, such as Death's Charge. `while_running()` is called before
        each step. It walks to points up to `spread` around the one it was told. False if the time is over. Raises Error if the
        player dies."""

    @staticmethod
    def approach(agent: int | Agent, distance: float = 1185.0) -> bool:
        """Goes towards an agent, but not closer than `distance`. False as for `run_to`."""

    @staticmethod
    def aggro(foe: int | Agent, timeout: float = 20.0) -> bool:
        """Runs towards a foe until it has noticed the player. False if it is gone, or if that did not happen in time. Raises
        Error if the player dies."""

    @staticmethod
    def start(to: _Point) -> None:
        """Starts to walk to a point, as a click on the ground does, and does not wait."""

    @staticmethod
    def follow_player(player: int | Agent) -> None:
        """Walks behind another player of the party until the next command, and does not wait."""

    @staticmethod
    def unstick() -> bool:
        """Sends `/stuck` if the player stands still, no foe is nearer than 240 and the last one is more than 10 seconds ago:
        too many of them can get an account banned. The first call only starts to count the seconds. True if it was sent."""

    @staticmethod
    def cancel() -> None:
        """Stops walking, attacking or using a skill."""

class _Fight:
    @staticmethod
    def kill_foes(
        leash: _Point | None = None,
        leash_range: float = 2000.0,
        *,
        range: float = ...,
        timeout: float = ...,
        chase: bool = ...,
        call_target: bool = ...,
        flag_heroes: bool = ...,
        approach_first: bool = ...,
        loot: bool = ...,
        chests: bool = ...,
        leave: Sequence[_Rarity] = ...,
        also: Sequence[_ItemName] = ...,
        until: Callable[[], Any] = ...,
    ) -> Ended:
        """Kills the foes around the player. Those further than `leash_range` from `leash` are left alone. `until()`
        is asked during and after each skill: once it says yes, this ends at once as `DONE`, and picks up nothing."""

    @staticmethod
    def sweep(
        first: Sequence[_Point] = (),
        hunt: bool = True,
        cover: float | None = None,
        *,
        range: float = ...,
        timeout: float = ...,
        chase: bool = ...,
        call_target: bool = ...,
        flag_heroes: bool = ...,
        approach_first: bool = ...,
        loot: bool = ...,
        chests: bool = ...,
        leave: Sequence[_Rarity] = ...,
        also: Sequence[_ItemName] = ...,
        until: Callable[[], Any] = ...,
    ) -> Ended:
        """Searches the whole map, as the action `sweep` of the JSON file does. Goes to the points of `first` before that, as far as
        a way leads there. Without `hunt` only foes that come close are fought. Ground closer than `cover` counts as seen: 2000, or
        1000 without `hunt`. `timeout` is for each fight. `until()` is asked on the way, and during and after each skill: once it
        says yes, this ends at once as `DONE`. The next call on this map then goes on from there: it remembers what was seen, and
        what is left of `first`. A dead player waits to be revived; raises PartyWiped if that takes two minutes, or at the sixth
        wipe."""

class _Skills:
    @staticmethod
    def use_skill(slot: int, target: int | Agent | None = None, timeout: float | None = None) -> bool:
        """Uses a skill and waits until it is done, for as long as it needs. False if it was not ready or was not seen to be
        used."""

    @staticmethod
    def start_skill(slot: int, target: int | Agent | None = None) -> bool:
        """Tells the player to use a skill, and does not wait or look whether that worked: its recharge or effect shows it later.
        False if nothing was sent: it was not recharged, there was not enough energy, or the player is dead. Adrenaline is not
        looked at. While another one is being cast, the game uses this one after it."""

    @staticmethod
    def use_skill_with(slot: int, other: int, delay: float, target: int | Agent | None = None) -> bool:
        """Uses a skill, and another one without casting time `delay` seconds later, while the first one is still being cast.
        False as for `use_skill`, and only for the first one."""

    @staticmethod
    def use_when_recharged(slot: int, target: int | Agent | None = None, timeout: float = 60.0) -> bool:
        """Waits until a skill is recharged and uses it at once. False if it was not seen to be used. Raises Error if the player
        dies, and Timeout if it does not recharge."""

    @staticmethod
    def force_skill(slot: int, target: int | Agent | None = None, timeout: float = 20.0) -> bool:
        """Uses a skill again and again until it worked, also while there is not enough energy. False if it was not recharged at
        the beginning, or if the foe it is for is dead. Raises Error if the player dies, and CommandLost after `timeout`."""

    @staticmethod
    def use_hero_skill(hero: int, slot: int, target: int | Agent | None = None) -> bool:
        """Makes a hero use a skill and waits until it is done. False if it was not ready, or was not seen to be used in the time
        it needs. Without a target the hero is the target."""

    @staticmethod
    def start_hero_skill(hero: int, slot: int, target: int | Agent | None = None) -> None:
        """Tells a hero to use a skill, and does not wait or look whether it does."""

    @staticmethod
    def has_effect(skill: _SkillName, hero: int | None = None) -> bool:
        """Whether the player or a hero has the effect of a skill."""

    @staticmethod
    def effect_time_left(skill: _SkillName, hero: int | None = None) -> float:
        """Seconds that the effect of a skill still lasts, 0 if it is not there."""

    @staticmethod
    def maintained(hero: int | None = None) -> list[tuple[int, int]]:
        """Enchantments that the player or a hero keeps up: the ID of each skill, and the ID of the agent that has it."""

    @staticmethod
    def drop_enchantment(skill: _SkillName, target: int | Agent | None = None) -> bool:
        """Ends an enchantment that the player maintains on the target, and looks whether it is gone. False if there is none.
        Raises CommandLost if it stays. Without a target the player is the target."""

    @staticmethod
    def is_recharged(slot: int, hero: int | None = None) -> bool: ...
    @staticmethod
    def skillbar(hero: int | None = None) -> list[Slot]:
        """The 8 places of the player or of a hero. Slot 1 is the first in the list."""

class _Party:
    @staticmethod
    def size() -> int:
        """Everyone in it, with the player."""

    @staticmethod
    def check_party_size(size: int) -> None:
        """Waits a moment until the party has this many members. Raises Error if it has not."""

    @staticmethod
    def heroes() -> list[Hero]: ...
    @staticmethod
    def other_players() -> list[Agent]:
        """The other players of the party that are in sight. Only in explorable areas: in outposts nobody, because the game does
        not tell there who is in the party."""

    @staticmethod
    def morale(hero: int | None = None) -> int:
        """Morale of the player or of a hero, in percent: below 0 it is a death penalty, down to -60. 0 for a hero that is not
        there."""

    @staticmethod
    def resign() -> None:
        """Gives up, and does not wait. With other players, the party is defeated once all have done so."""

    @staticmethod
    def is_hard_mode() -> bool: ...
    @staticmethod
    def is_party_wiped() -> bool:
        """The player is dead, and no living hero has a skill to revive."""

    @staticmethod
    def flag_hero(hero: int, at: _Point) -> None: ...
    @staticmethod
    def unflag_hero(hero: int) -> None: ...
    @staticmethod
    def flag_party(at: _Point) -> None:
        """Sends all heroes to a point."""

    @staticmethod
    def spread_heroes(distance: float = 260.0) -> None:
        """Sends the heroes to places beside and behind the player, turned towards the nearest foe, and leaves them there. The
        first ones stand `distance` away."""

    @staticmethod
    def call_all_back() -> None:
        """Calls all heroes back, also those with a flag of their own."""

    @staticmethod
    def set_behaviour(hero: int, behaviour: _Behaviour) -> None: ...
    @staticmethod
    def switch_skills(hero: int, slots: Sequence[int], on: bool) -> None:
        """Decides whether a hero uses these skills by itself."""

    @staticmethod
    def show_title(title: str | None) -> None:
        """Shows a title of the character, by its name as in the bot files, or none."""

    @staticmethod
    def title_points(title: str) -> int:
        """Points of the character in a title, by its name as in the bot files. It need not be shown."""

    @staticmethod
    def is_title_maxed(title: str | int) -> bool:
        """Whether the character has the last tier of a title. The cartographer titles have no name here: they are 1 for
        Prophecies, 2 for Factions and 18 for Nightfall."""

    @staticmethod
    def change_weapon_set(set: int) -> None: ...

class _Map:
    @staticmethod
    def id() -> int: ...
    @staticmethod
    def name() -> str | None: ...
    @staticmethod
    def is_on(map: _MapName) -> bool: ...
    @staticmethod
    def is_outpost() -> bool: ...
    @staticmethod
    def is_explorable() -> bool: ...
    @staticmethod
    def wait_for_map(map: _MapName, timeout: float = 30.0) -> None: ...
    @staticmethod
    def wait_loaded() -> None:
        """Waits until the map has loaded, and skips cinematics. Returns at once if there is nothing to wait for."""

    @staticmethod
    def vanquish() -> tuple[int, int]:
        """Foes killed and foes left. Only counted in hard mode."""

    @staticmethod
    def check_vanquished() -> None:
        """Raises Error if foes are left."""

class _Travel:
    @staticmethod
    def travel_to(outpost: _MapName) -> None: ...
    @staticmethod
    def prepare_town(hard_mode: bool | None = None, free_slots: int | None = None) -> None:
        """Gets ready in the middle of a run, as before it. With fewer than `free_slots` empty slots in the bags they are cleared
        first, as far as the user permits it, which can lead to another town. Then, in an outpost, this sets the mode, and the
        party: the team of the user for a party of this size, or without one the heroes that were there when the run began. A bot
        with heroes of its own gets those. Outside of an outpost this only looks after the bags. What is left out is as in the JSON
        file. Raises Refused if there still are too few empty slots, and Error if the mode cannot be set."""

    @staticmethod
    def leave_outpost(
        way: Sequence[_Point], map: _MapName, back: Sequence[_Point] = (), resign: bool = True
    ) -> None:
        """Leaves an outpost on foot, straight from point to point and around what is in the way. The last point of `way` is the
        exit to `map`. If the player begins far away from it, this
        goes back once, along the points of `back`, and out again: then every later run begins at the exit. After the script,
        the party resigns instead of travelling, so that it comes back to the exit. Not with `resign=False`, for runs that end
        in a place where that does not work. `map` can be the outpost itself, if the area behind it has the same ID."""

    @staticmethod
    def enter_mission(at: _Point, dialogs: Sequence[int]) -> None:
        """Enters the mission of the outpost: goes to the NPC near a point and gives these answers. After the script, the party
        resigns instead of travelling."""

    @staticmethod
    def enter_challenge(map: _MapName, timeout: float = 60.0) -> None:
        """Enters the challenge or mission of the outpost, as its button does, and waits until `map` has loaded, which can have
        the ID of the outpost. Raises CommandLost if nothing happens within `timeout` seconds. It is not tried again, as it
        may have used up a scroll. After the script, the party resigns instead of travelling, and comes back to the outpost
        where this was called."""

    @staticmethod
    def find_exit(at: _Point, map: _MapName | None = None) -> int:
        """Finds the way out of the map to the exit nearest to `at`, for when only that is known, waits until the map behind it
        has loaded, and gives its ID. Fights, picks up items and opens chests on the way. With `map` it has to be that one, and
        after the script, the party then resigns instead of travelling. Raises Error if the player does not get out, or was sent
        to another map before it was near the exit."""

    @staticmethod
    def walk_to(map: _MapName) -> int:
        """Walks to another map, through all that lie between, and gives the ID of the last one: during a festival it can be
        another one than that of the usual town. Fights, picks up items and opens chests on the way. Raises Error if no way on
        foot is known or open, or if the party was sent away on the way."""

    @staticmethod
    def exit_to(at: _Point, map: _MapName) -> None:
        """Walks straight through an exit into another map. The player should be close to it already."""

    @staticmethod
    def take_exit(at: _Point) -> int:
        """The same without knowing where the exit leads. Gives the ID of the map behind it. Raises Error if the player does
        not get out."""

    @staticmethod
    def resign_and_return(outpost: _MapName | None = None) -> None:
        """Gives up and goes back to the outpost the party came from: the `start` of the JSON file if left out. A
        bot with `"start": "here"` has to name it."""

class Area:
    """What the game knows about a map, whether or not the character was ever there."""

    @property
    def id(self) -> int: ...
    @property
    def name(self) -> str | None: ...
    @property
    def kind(self) -> str | None:
        """Such as "explorable", "outpost", "city", "mission_outpost", "cooperative_mission" or "dungeon"."""

    @property
    def campaign(self) -> str | None:
        """"core", "prophecies", "factions", "nightfall", "eye_of_the_north" or "bonus_pack"."""

    @property
    def continent(self) -> str | None:
        """"kryta" with Prophecies and Eye of the North, "cantha", "elona", "battle_isles", "realm_of_torment" or
        "developers"."""

    @property
    def party_limit(self) -> int | None: ...
    @property
    def is_vanquishable(self) -> bool: ...
    @property
    def is_on_world_map(self) -> bool: ...
    @property
    def is_pvp(self) -> bool: ...
    @property
    def rectangle(self) -> tuple[int, int, int, int] | None:
        """Left, top, right and bottom on the world map. None if it has no place there."""

    def squares(self) -> set[_Square]:
        """The squares of the world map in its rectangle, whether or not they can be uncovered."""

class Outpost:
    """A town or an outpost, from the list of the program."""

    @property
    def id(self) -> int:
        """Of the map without a festival."""

    @property
    def id_today(self) -> int:
        """Of the map that it is today: another one while the town is decorated for a festival."""

    @property
    def name(self) -> str: ...
    @property
    def kind(self) -> str:
        """"town", "outpost", or "mission" for the outpost of a mission."""

    @property
    def campaign(self) -> str:
        """"Prophecies", "Factions", "Nightfall", "Eye of the North", or "Core" on the Battle Isles."""

    @property
    def region(self) -> str:
        """Such as "Shing Jea Island"."""

class _World:
    @staticmethod
    def area(map: _MapName) -> Area: ...
    @staticmethod
    def areas() -> list[Area]:
        """All maps of the game. They never change, so once is enough."""

    @staticmethod
    def outposts() -> list[Outpost]:
        """All towns and outposts by campaign and region, whether or not the character can travel there. Without The Deep and
        Urgoz's Warren, to which nobody can travel."""

    @staticmethod
    def vanquished() -> set[int]:
        """IDs of the areas that the character has vanquished. A new one can be missing for a moment."""

    @staticmethod
    def unlocked() -> set[int]:
        """IDs of the outposts that the character can travel to."""

    @staticmethod
    def missions(hard_mode: bool = False, bonus: bool = False) -> set[int]:
        """IDs of the missions that the character has done, or with `bonus` of those whose bonus it has."""

    @staticmethod
    def to_uncover() -> set[_Square]:
        """The squares that can still be uncovered on the continent the player is on: the game holds no other one. Raises
        Error on a continent without a cartographer title."""

    @staticmethod
    def squares_from_here() -> set[_Square]:
        """The squares that can be uncovered from the ground of the current map, also those that are already."""

    @staticmethod
    def place_to_uncover(skip: Iterable[Sequence[int]] = ()) -> tuple[Position, _Square] | None:
        """The nearest place on the current map from which something is left to uncover, for `gw.move.go_to`, and the square
        it is in. None if there is none or no way to it. Places in the squares of `skip` are left out."""

    @staticmethod
    def exits() -> list[Position]:
        """Where the exits of the current map are. Where they lead is not known before one is taken."""

    @staticmethod
    def way(start: _MapName, to: _MapName) -> list[tuple[int, Position, int, Position]] | None:
        """The exits to go through one after the other to walk from one map to another, as `gw.travel.walk_to` does: for each the
        ID of its map, its place, the ID of the map behind it, and the exit there that leads back, near which the party comes in.
        Empty on the same map, and None if no way is known."""

    @staticmethod
    def on_world_map(at: _Point) -> tuple[float, float] | None:
        """A point of the current map as (x, y) on the world map, in the units of `Area.rectangle`. None if the map has no
        place there."""

class _Notes:
    @staticmethod
    def load(name: str, default: Any = None) -> Any:
        """What was saved under this name, by any script. `default` if there is nothing yet. Raises Error if the file has a
        mistake in it."""

    @staticmethod
    def save(name: str, value: Any) -> None:
        """Saves lists, dicts, texts, numbers, True, False and None for later runs, in place of what was there. A name has
        up to 40 of the letters a to z, digits and _. As in all JSON, the keys of a dict come back as texts, and tuples as
        lists. Never put the name of a character into it."""

class _Items:
    @staticmethod
    def count_carried(item: _ItemName) -> int:
        """Pieces of an item in the bags of the character."""

    @staticmethod
    def free_slots() -> int:
        """Empty slots in the bags of the character."""

    @staticmethod
    def gold() -> int:
        """Gold that the character carries. Not what is in the storage chest."""

    @staticmethod
    def stored_gold() -> int:
        """Gold in the storage chest."""

    @staticmethod
    def buy_material(material: _ItemName, amount: int, gold: int) -> int:
        """Spends the user's gold. Buys a basic material from the trader of the town, ten at a time, until the character has `amount`
        pieces, for `gold` at most. The gold comes out of the storage chest, and what is left of it goes back. Gives how many
        pieces were bought. Raises Refused if only the user can help: too little gold, a price that is too high, no room, or no
        trader that is known here."""

    @staticmethod
    def take_from_storage(material: _ItemName, amount: int) -> int:
        """Takes a material out of the storage chest until the character has `amount` pieces. They come in stacks, so there can be
        some more. Gives how many came, and does not fail if the chest has too few. Only in outposts."""

    @staticmethod
    def use_item(item: _ItemName) -> bool:
        """Uses one piece of an item. False if there is none. Raises CommandLost if nothing came of it."""

    @staticmethod
    def ask_for_bonus_items() -> None:
        """Asks for the bonus items of the account with `/bonus`, and does not wait. Nothing comes if the account has none."""

    @staticmethod
    def use_consumables() -> None:
        """Uses the consumables of `use` that are due, as the functions that walk or fight do. For scripts that only use
        `gw.move.start`."""

    @staticmethod
    def save_consumables(names: Sequence[Literal["conset", "summoning_stone"]]) -> None:
        """Saves these consumables of `use` for later: they are not used until this is called again without them."""

    @staticmethod
    def raise_morale() -> bool:
        """Uses items against the death penalty until nobody has one, if `use` has `morale` and the user permits it. False if
        somebody still has one."""

    @staticmethod
    def use_powerstone() -> bool:
        """Uses a Powerstone of Courage, which revives the party and takes away its death penalty, if `use` has `morale` and the
        user permits it. False if not, if there is none, or if nothing came of it."""

    @staticmethod
    def pick_up_dungeon_keys() -> bool:
        """Picks up the keys in sight, whatever the user's loot settings say. Whether the character carries a key then that is no
        lockpick."""

    @staticmethod
    def use_object(at: _Point, times: int = 1) -> None:
        """Goes to the lever, door or anything else nearest to a point, and uses it. Raises Error if nothing is there. Whether it
        did something cannot be read. With `times` it is used more often, a second apart, so that a lost command does not
        matter."""

    @staticmethod
    def drop_bundle() -> None:
        """Puts down what the player carries in both hands. Raises CommandLost if it still seems to carry something."""

    @staticmethod
    def equip(item: _ItemName, set: int) -> bool:
        """Changes to weapon set 1 to 4 and puts an item into it, if it is not there yet. False if the character has none. Raises
        CommandLost if nothing came of it."""

    @staticmethod
    def pick_up_items(
        range: float = 5000.0,
        while_walking: Callable[[], Any] | None = None,
        leave: Sequence[_Rarity] = (),
        also: Sequence[_ItemName] = (),
    ) -> None:
        """Picks up what the user's loot settings want, this far away. Foes do not interrupt it. `while_walking()` is called
        before each step, for example to stay alive. Items of the rarities in `leave` stay there, and those in `also` are
        picked up in any case."""

    @staticmethod
    def on_ground(item: _ItemName | None = None) -> list[Agent]:
        """Items on the ground that the player may pick up, the nearest first. With an item only those."""

    @staticmethod
    def pick_up(agent: int | Agent, timeout: float = 20.0) -> bool:
        """Picks up one item from the ground, whatever the user's loot settings say. False if it still lies there in the end."""

    @staticmethod
    def open_chests(
        range: float = 1000.0,
        while_walking: Callable[[], Any] | None = None,
        leave: Sequence[_Rarity] = (),
        also: Sequence[_ItemName] = (),
    ) -> int:
        """Opens the chests this far away, and picks up what falls out. Gives their number. One that is behind something is
        tried again the next time, three times at most. `while_walking()` is called before each step. `leave` and `also` are as for `pick_up_items`."""

    @staticmethod
    def chests(range: float = 5000.0, around: _Point | None = None) -> list[Agent]:
        """Chests this far away from the player or from a point that are still closed, the nearest first. Without those that
        `open_chests` has given up."""

class _Npc:
    @staticmethod
    def talk(at: _Point | None = None, model: int | None = None, dialogs: Sequence[int] = ()) -> None:
        """Goes to the nearest NPC, near the point `at` or of this model, and gives these answers one after the other."""

    @staticmethod
    def kneel() -> None:
        """Kneels, so that the champion of a god appears in front of its statue. Look whether it did."""

    @staticmethod
    def answer(dialogs: Sequence[int]) -> None: ...
    @staticmethod
    def watch_dialogs() -> None:
        """From now on `offers` tells what NPCs offer. To be called before talking to them. Raises Error if that cannot be
        read."""

    @staticmethod
    def offers() -> list[tuple[int, str | None]]:
        """The answers that the open dialog offers now, each with its number for `answer` and its text in the language of the
        game, None if that is not known. Empty without a dialog. Raises Error without `watch_dialogs`."""

    @staticmethod
    def open(npc: int | Agent) -> None:
        """Goes to this NPC in a straight line and talks to it."""

    @staticmethod
    def dialog(timeout: float = 3.0) -> tuple[int, str | None, list[tuple[int, str | None]]] | None:
        """The open dialog once all of it is there: the ID of the NPC, its text, and the same as `offers`. None if there is
        none. Raises Error without `watch_dialogs`."""

    @staticmethod
    def name(npc: int | Agent) -> str | None:
        """The name of an NPC in the language of the game. None if it is not known, or not yet: the game tells it a moment after
        the first question. Always None without `watch_dialogs`."""

    @staticmethod
    def ask_prices(npc: int | Agent) -> bool:
        """After `open`: asks the trader whose dialog is open for the price of all its wares, for the recording, and buys nothing.
        False if it is no trader. Needs `watch_dialogs` before it was opened."""

    @staticmethod
    def take_blessing(at: _Point, faction: Literal["luxon", "kurzick"]) -> None: ...
    @staticmethod
    def take_title_blessing(at: _Point, title: str) -> bool:
        """Takes the blessing for a title such as "norn" or "asura" from the NPC near a point. False if the title has 160,000
        points: then it does nothing. If the points cannot be read, it takes the blessing."""


class _Quests:
    @staticmethod
    def is_in_log(quest: _QuestName) -> bool: ...
    @staticmethod
    def has_reward(quest: _QuestName) -> bool:
        """Whether a quest is done and its reward can be taken."""

    @staticmethod
    def take(quest: _QuestName) -> None:
        """Takes a quest from the NPC whose dialog is open. Does nothing if it is in the log already."""

    @staticmethod
    def take_reward(quest: _QuestName) -> None:
        """Takes the reward of a quest from the NPC whose dialog is open. Raises Error if there is none yet."""

    @staticmethod
    def abandon(quest: _QuestName) -> bool:
        """Takes a quest out of the log, wherever the player is. False if it is not there."""

agents: _Agents
move: _Move
fight: _Fight
skills: _Skills
party: _Party
map: _Map
travel: _Travel
npc: _Npc
items: _Items
quests: _Quests
world: _World
notes: _Notes
