"""Finds out where the bots go, for the routes in the tab Community: plays each one in a made-up game that only notes the places.

    python3 tools/website/scripts/bot-routes/trace.py          # writes bots.json and ways.json in tools/website/src/community
    python3 tools/website/scripts/bot-routes/trace.py farms/raptors   # only shows this one

Bots in Python run as they are, with another module `gw`. In it nobody dies, every walk succeeds, and foes stand wherever a bot looks for
them and die after a while. Only places that are written in the script are noted, never those of made-up foes. So what comes out is the way
as its author has drawn it, and nothing about what happens on it.

A bot is written with a few places, and goes around the walls between them. That way is in ways.json: `mcp ways` finds it on the ground of
the maps, from the exit through which the player comes in.
"""

import ast
import contextlib
import hashlib
import importlib
import io
import itertools
import json
import math
import multiprocessing
import random
import re
import sqlite3
import subprocess
import sys
import types
import warnings
from pathlib import Path

HOME = Path(__file__).resolve().parents[4]
BOTS = HOME / "bots"
OUT = HOME / "tools/website/src/community/bots.json"
WAYS = OUT.with_name("ways.json")
FOLDERS = {"farms", "runs", "missions", "campaign", "titles"}
# They have no way of their own: they go wherever something is left to do
WITHOUT_WAY = {"farms/nicholas_the_traveler", "titles/cartographer", "titles/cartographer_vanquish", "titles/vanquisher"}
MOST_CALLS = 60_000


class Over(BaseException):
    """The bot does not come to an end in this game."""


class Point(tuple):
    """A place that nobody has written down."""

    def __new__(cls, x, y):
        return super().__new__(cls, (float(x), float(y)))

    x = property(lambda self: self[0])
    y = property(lambda self: self[1])

    def distance_to(self, other):
        return away(self, other)

    def towards(self, angle, distance):
        return Point(self.x + math.cos(angle) * distance, self.y + math.sin(angle) * distance)


def place(it):
    return it.position if isinstance(it, Agent) else it


def away(one, other):
    (x, y), (a, b) = place(one), place(other)
    return math.hypot(x - a, y - b)


class Anything(int):
    """The number of a kind of foe that is always the one that a bot looks for, and never one that it leaves alone."""

    __hash__ = int.__hash__
    is_never_left = True

    def __eq__(self, other):
        return isinstance(other, int)

    def __ne__(self, other):
        return self.is_never_left


class Agent:
    def __init__(self, game, at, id=1, allegiance="foe"):
        self.game, self.position, self.id, self.allegiance = game, Point(*at), id, allegiance
        self.model = Anything(id)
        self.kind = "living"
        self.profession, self.level, self.skill = "assassin", 20, None
        self.health, self.health_points, self.energy, self.max_energy = 1.0, 480.0, 60.0, 60
        self.is_dead = self.is_casting = self.is_knocked_down = self.is_hexed = self.has_condition = self.is_spirit = False
        self.is_moving = self.is_enchanted = self.is_boss = self.is_fighting = True

    def distance_to(self, other):
        # Whoever is looked for near a place that is written in the script stands there
        # The same goes for the player after a new map has loaded
        if self.game.is_close and (self.id != 1 or not self.game.has_moved) and not isinstance(place(other), Point):
            return 100.0
        return away(self, other)

    def __iter__(self):
        return iter(self.position)


class Game:
    """What the bot sees. `foes_live` is how often it can look at the foes of one place before they are dead."""

    def __init__(self, start, foes_live, seed, name_of, is_close=False, variant=None, level=1, profession="warrior", is_fast=False):
        self.is_fast = is_fast
        self.start, self.foes_live, self.name_of, self.is_close, self.variant = start, foes_live, name_of, is_close, variant
        self.bar = 1
        self.is_dead = False
        self.level, self.profession = level, profession
        # The map behind an exit whose name the bot has not said yet
        self.is_unknown = start == "here"
        self.random = random.Random(seed)
        self.time = 0.0
        self.calls = 0
        self.at = Point(1e5, 1e5)
        self.map, self.is_outpost = start, True
        self.looks = 0
        self.has_moved = False
        self.on_the_way = None
        self.quests = {}
        self.asked = {}
        self.effects = {}
        self.name = None
        # What is noted: [map, [do, point, name]], a new one on each map
        self.legs = []
        self.back = None

    def tick(self, seconds=0.05):
        self.calls += 1
        self.time += seconds
        if self.calls > MOST_CALLS:
            raise Over("too many calls")

    def note(self, do, *points):
        if not self.legs or self.legs[-1]["map"] != self.map or self.legs[-1]["is_outpost"] != self.is_outpost:
            self.legs.append({"map": self.map, "is_outpost": self.is_outpost, "did": []})
        for it in points:
            # Those of foes and people are made up
            if isinstance(it, (Point, Agent)):
                continue
            x, y = it
            self.legs[-1]["did"].append([do, [round(x), round(y)], self.name])

    def go(self, do, to, arrives=True):
        self.note(do, to)
        here = Point(*place(to))
        if away(self.at, here) > 700:
            self.looks = 0
        # On the way for a few looks, so that the bot can meet foes there
        if not arrives and self.on_the_way and self.on_the_way[1] == here:
            return self.tick(1)
        arrives = arrives or self.is_fast
        self.on_the_way = None if arrives else [3, here]
        self.at = here if arrives else Point(here.x + 1300, here.y)
        self.has_moved = True
        self.tick(1)

    def look_at_player(self):
        self.tick(0.01)
        if self.on_the_way:
            self.on_the_way[0] -= 1
            if self.on_the_way[0] < 0:
                self.at, self.on_the_way = self.on_the_way[1], None

    def enter(self, map, is_outpost=False):
        self.map, self.is_outpost, self.is_unknown = map, is_outpost, False
        self.at, self.looks, self.has_moved, self.on_the_way = Point(1e5, 1e5), 0, False, None
        if not is_outpost:
            self.legs.append({"map": map, "is_outpost": False, "did": []})
        self.tick(5)

    def foes(self, reach=None, around=None):
        self.tick()
        self.looks += 1
        if self.is_outpost or self.looks > self.foes_live:
            if self.looks > self.foes_live + 6:
                self.looks = 0
            return []
        middle = place(around if around is not None else self.at)
        return [Agent(self, (middle[0] + 60 + 9 * i, middle[1] + 60), 100 + i) for i in range(8)]


class Slot:
    skill, is_recharged, adrenaline, is_disabled = 1, True, 250, False


class Hero:
    def __init__(self, number):
        self.number, self.name, self.agent = number, f"Hero {number}", 10 + number


class Ended:
    DONE, TIME_LIMIT, MAP_CHANGED, PARTY_WIPED = "done", "time limit", "map changed", "party wiped"


def module_of(game):
    """The module `gw` of this game. Its functions are described in crates/gw-python/gw.pyi."""
    gw = types.ModuleType("gw")
    gw.ADJACENT, gw.NEARBY, gw.AREA, gw.EARSHOT, gw.SPELLCAST = 166.0, 252.0, 322.0, 1012.0, 1248.0
    gw.LONGBOW, gw.SPIRIT, gw.COMPASS = 1498.0, 2512.0, 5020.0

    class Error(Exception):
        pass

    gw.Error = Error
    for name in ("Timeout", "CommandLost", "PartyWiped", "NotLoaded", "Unreadable", "Interrupted"):
        setattr(gw, name, type(name, (Error,), {}))
    gw.RunOver = type("RunOver", (BaseException,), {})
    for name in ("Stopped", "GameClosed", "Refused", "TimeUp"):
        setattr(gw, name, type(name, (gw.RunOver,), {}))
    gw.Position, gw.Agent, gw.Ended, gw.Slot, gw.Hero = Point, Agent, Ended, Slot, Hero

    def nothing(result=None):
        def call(*_, **__):
            game.tick()
            return result

        return call

    def group(**functions):
        # What is not here does nothing
        class Group:
            def __getattr__(self, name):
                return nothing()

        made = Group()
        for name, function in functions.items():
            setattr(made, name, function)
        return made

    def wait_until(what, timeout, done, interval=0.25, alive=False):
        until = game.time + timeout
        while not done():
            game.tick(interval)
            if game.time <= until:
                continue
            # Some wait for their own death, and some for the end of a mission
            game.is_dead = True
            if not alive and done():
                game.is_dead = False
                return
            # and some until somebody has brought them away
            game.is_dead, here = False, game.at
            game.at, game.has_moved, game.on_the_way = Point(1e5, 1e5), True, None
            if done():
                return
            game.at, game.is_unknown = here, True
            if not done():
                raise gw.Timeout(what)

    def step(number, total, name):
        game.name = str(name)

    gw.sleep = gw.sleep_about = lambda seconds: game.tick(seconds)
    gw.wait_until, gw.step = wait_until, step
    gw.now = lambda: (game.tick(0.01), game.time)[1]
    gw.time_left = lambda: 1e6
    gw.variant = lambda: game.variant
    gw.check_stop = gw.debug = gw.info = gw.warn = gw.error = nothing()

    def player():
        game.look_at_player()
        me = Agent(game, game.at, 1, "team")
        me.is_dead, me.level, me.profession = game.is_dead, game.level, game.profession
        if game.is_dead:
            me.health = 0.0
        return me

    def agent(id):
        game.tick()
        # Whom a bot looks at again is dead now and then
        if isinstance(id, Agent):
            found = Agent(game, id.position, id.id, id.allegiance)
        else:
            found = Agent(game, game.at, id)
        if found.id >= 100:
            game.looks += 1
            if game.looks > game.foes_live:
                found.is_dead, found.health = True, 0.0
        return found

    def middle(around, range=312.0):
        foes = game.foes(range, around)
        return foes[0].position if foes else None

    def everybody():
        npc = Agent(game, (game.at[0] + 50, game.at[1]), 50, "npc")
        thing = Agent(game, (game.at[0], game.at[1] + 50), 51, "other")
        thing.kind = "item"
        return [player(), npc, thing, *game.foes()]

    gw.agents = group(
        player=player,
        agent=agent,
        all=everybody,
        foes=game.foes,
        foes_in_range=lambda range, around=None: len(game.foes(range, around)),
        middle_of_foes=middle,
        target=lambda: next(iter(game.foes()), None),
    )

    def walk(do, result):
        def go(to, *_, **options):
            game.go(do, to)
            for key in ("while_running", "until"):
                if options.get(key):
                    options[key]()
            return result

        return go

    def follow(path, *_, **__):
        for to in path:
            game.go("walk", to)
        return Ended.DONE

    gw.move = group(
        move_to=walk("walk", Ended.DONE),
        follow=follow,
        walk_and_fight=walk("fight", Ended.DONE),
        go_to=lambda to, fight=True, *_, **options: walk("fight" if fight else "walk", Ended.DONE)(to, **options),
        run_to=walk("walk", True),
        run_through=walk("walk", True),
        approach=walk("walk", True),
        aggro=walk("walk", True),
        start=lambda to: game.go("walk", to, arrives=False),
        unstick=nothing(False),
    )

    def kill(leash=None, *_, **__):
        if leash is not None:
            game.note("fight", leash)
        game.looks = game.foes_live + 1
        game.tick(5)
        return Ended.DONE

    def sweep(first=(), until=None, **_):
        for to in first:
            game.go("fight", to)
            if until:
                until()
        game.is_over = True
        game.tick(60)
        return Ended.DONE

    gw.fight = group(kill_foes=kill, sweep=sweep)

    def used(result=True):
        def use(slot, *_, **__):
            game.tick(1)
            game.effects[slot] = game.time
            return result

        return use

    gw.skills = group(
        use_skill=used(),
        start_skill=used(),
        use_skill_with=used(),
        use_when_recharged=used(),
        force_skill=used(),
        use_hero_skill=nothing(True),
        # Now one, now the other, so that both ways through a bot are seen and nothing waits for ever
        has_effect=lambda *_, **__: (game.tick(0.2), game.random.random() < 0.5)[1],
        effect_time_left=lambda *_, **__: (game.tick(0.2), game.random.random() * 20)[1],
        is_recharged=lambda *_, **__: (game.tick(0.2), game.random.random() < 0.5)[1],
        maintained=nothing([]),
        skillbar=lambda *_: [types.SimpleNamespace(skill=game.bar, is_recharged=True, adrenaline=250, is_disabled=False)] * 8,
        drop_enchantment=nothing(True),
    )
    gw.party = group(
        size=nothing(8),
        heroes=nothing([Hero(number) for number in range(1, 8)]),
        other_players=nothing([]),
        morale=nothing(0),
        is_hard_mode=nothing(True),
        is_party_wiped=nothing(False),
        title_points=nothing(0),
        is_title_maxed=nothing(False),
        flag_party=lambda at: game.note("stay", at),
        flag_hero=lambda hero, at: game.note("stay", at),
    )
    same = lambda one, other: game.name_of(one) == game.name_of(other)

    def is_on(map):
        game.tick()
        if game.is_unknown and not same(map, game.map):
            game.enter(map, game.map == "here")
        return same(map, game.map)

    def wait_for_map(map, *_, **__):
        if not same(map, game.map) or game.is_outpost:
            game.enter(map)

    gw.map = group(
        id=lambda: game.name_of(game.map),
        name=lambda: str(game.map),
        is_on=is_on,
        is_outpost=lambda: (game.tick(), game.is_outpost)[1],
        is_explorable=lambda: (game.tick(), not game.is_outpost)[1],
        wait_for_map=wait_for_map,
        vanquish=nothing((100, 0)),
    )

    def leave(way, map, back=(), resign=True):
        game.note("walk", *way)
        if back:
            game.back = {"map": map, "points": [[round(x), round(y)] for x, y in back]}
        game.enter(map)

    def exit_to(at, map, *_, **__):
        game.note("exit", at)
        game.enter(map)

    def travel(outpost=None, *_, **__):
        game.enter(outpost or game.start, True)

    def enter_mission(at, dialogs=()):
        game.note("talk", at)
        game.enter(game.map)
        game.is_unknown = True

    gw.travel = group(
        travel_to=travel,
        leave_outpost=leave,
        enter_mission=enter_mission,
        enter_challenge=lambda map, *_, **__: game.enter(map),
        find_exit=lambda at, map=None: (exit_to(at, map), game.name_of(map))[1],
        walk_to=lambda map: (game.enter(map), game.name_of(map))[1],
        exit_to=exit_to,
        resign_and_return=travel,
    )

    def talk(at=None, *_, **__):
        if at is not None:
            game.go("talk", at)
        game.tick(1)

    gw.npc = group(
        talk=talk,
        open=talk,
        take_blessing=lambda at, faction: talk(at),
        take_title_blessing=lambda at, title: (talk(at), True)[1],
        offers=nothing([]),
        name=nothing("Somebody"),
        dialog=nothing(None),
        ask_prices=nothing(True),
    )

    def take(quest):
        game.quests[quest] = 0
        game.tick(1)

    def has_reward(quest):
        # It is done after somebody has looked a few times
        game.tick(1)
        if quest not in game.quests:
            return False
        game.quests[quest] += 1
        return game.quests[quest] > 3

    def is_in_log(quest):
        game.tick()
        game.asked[quest] = game.asked.get(quest, 0) + 1
        # Whoever waits for it has taken it in another way
        if game.asked[quest] > 6:
            game.quests.setdefault(quest, 0)
        return quest in game.quests

    gw.quests = group(
        is_in_log=is_in_log,
        has_reward=has_reward,
        take=take,
        take_reward=lambda quest: game.quests.pop(quest, None),
        abandon=lambda quest: game.quests.pop(quest, None) is not None,
    )
    def use_object(at, times=1):
        game.go("use", at)
        # A wurm that somebody gets into has other skills
        game.bar += 1

    def on_ground(item=None):
        game.tick()
        return [Agent(game, game.at, 60, "other")] if item is not None and game.random.random() < 0.5 else []

    gw.items = group(
        count_carried=nothing(100),
        free_slots=nothing(20),
        gold=nothing(10_000),
        stored_gold=nothing(100_000),
        use_item=nothing(True),
        raise_morale=nothing(True),
        use_powerstone=nothing(True),
        pick_up_dungeon_keys=nothing(True),
        equip=nothing(True),
        on_ground=on_ground,
        pick_up=nothing(True),
        open_chests=nothing(1),
        chests=nothing([]),
        use_object=use_object,
    )
    gw.notes = group(load=lambda name, default=None: default)
    gw.world = group(vanquished=nothing(set()), unlocked=nothing(set()), outposts=nothing([]), areas=nothing([]))
    return gw


def points_in(path):
    """All places that are written in a script and in those that it uses."""
    found, seen, left = set(), set(), [path]
    while left:
        path = left.pop()
        if path in seen or not path.exists():
            continue
        seen.add(path)
        for node in ast.walk(ast.parse(path.read_text())):
            if isinstance(node, (ast.Import, ast.ImportFrom)):
                names = [node.module] if isinstance(node, ast.ImportFrom) else [it.name for it in node.names]
                left += [path.with_name(f"{name}.py") for name in names if name]
            if isinstance(node, (ast.Tuple, ast.List)) and len(node.elts) in (2, 3):
                try:
                    x, y = ast.literal_eval(node)[:2]
                except (ValueError, TypeError):
                    continue
                if all(isinstance(it, (int, float)) for it in (x, y)) and max(abs(x), abs(y)) > 900:
                    found.add((round(x), round(y)))
    return found


def play(bot, script, name_of, foes_live, seed, is_close, variant, level, is_fast):
    profession = next((it["profession"] for it in bot.get("player", [])), "warrior")
    Anything.is_never_left = seed % 8 > 3
    game = Game(bot["start"], foes_live, seed, name_of, is_close, variant, level, profession, is_fast)
    sys.modules["gw"] = module_of(game)
    folder = str(script.parent)
    before = set(sys.modules)
    sys.path.insert(0, folder)
    ended = None
    try:
        with contextlib.redirect_stdout(io.StringIO()), warnings.catch_warnings():
            warnings.simplefilter("ignore")
            module = importlib.import_module(script.stem)
            if "realm" in sys.modules:
                sys.modules["realm"].is_pantheon_week = lambda now: True
            module.run(sys.modules["gw"])
    except KeyboardInterrupt:
        raise
    except BaseException as error:
        ended = f"{type(error).__name__}: {error}"
    finally:
        sys.path.remove(folder)
        for name in set(sys.modules) - before:
            if getattr(sys.modules[name], "__file__", None) and str(BOTS) in str(sys.modules[name].__file__):
                del sys.modules[name]
    return game, ended


def best_of(bot, script, name_of, variant=None, level=1):
    """The way that has the most of the places that are written in the script."""
    written = points_in(script)
    best = None
    for foes_live in (0, 3, 8, 25, 80):
        for seed in range(16):
            game, ended = play(bot, script, name_of, foes_live, seed, seed % 2 == 1, variant, level, seed % 4 > 1)
            seen = {tuple(it[1]) for leg in game.legs for it in leg["did"]}
            seen |= {tuple(it) for it in (game.back or {"points": []})["points"]}
            score = (len(seen & written), ended is None, -game.calls)
            if best is None or score > best[0]:
                best = (score, game, len(seen & written), len(written), written - seen)
    return best[1:]


def names():
    """The numbers of all maps by their names in the bots, and which of them are outposts."""
    text = (HOME / "crates/gw-data/src/generated/maps.rs").read_text()
    ids = {name: int(id) for name, id in re.findall(r'\("([A-Z0-9_]+)", MapId\((\d+)\)\)', text)}
    lines = (HOME / "crates/gw-data/src/outposts.txt").read_text().splitlines()
    return ids, {int(it.split("\t")[0]) for it in lines if it[:1].isdigit()}


IDS, OUTPOSTS = names()


def number_of(map):
    return map if isinstance(map, int) else IDS.get(map) or IDS.get(f"{map}_DEFAULT", map)


# Those that go to another map after the action, and those that begin a mission on a map with the number of its outpost
def play_actions(bot):
    """The way of a bot in JSON: docs/bot-format.md."""
    game = Game(bot["start"], 0, 0, number_of)
    arrive = lambda map, is_mission=False: game.enter(map, not is_mission and number_of(map) in OUTPOSTS)
    for action in bot["actions"]:
        do, at = action["do"], action.get("at")
        game.name = action.get("note")
        point = [tuple(at)] if at else []
        if do == "leave_outpost":
            game.note("walk", *map_points(action["way"]))
            if action.get("back"):
                game.back = {"map": action["map"], "points": [[round(x), round(y)] for x, y in action["back"]]}
            game.enter(action["map"])
        elif do in ("run", "run_past"):
            game.note("walk", *map_points(action["points"]))
        elif do == "route":
            game.note("fight", *map_points(action["points"]))
        elif do == "exit":
            game.note("exit", *point)
            arrive(action["map"])
        elif do in ("wait_map", "enter_mission"):
            arrive(action["map"], do == "enter_mission" or action.get("mission", False) or number_of(action["map"]) == number_of(game.map))
        elif do == "travel":
            game.enter(action["map"], True)
        elif do in ("clear", "hold", "keg_boss", "bear", "defend"):
            game.note("fight", *point)
        elif do == "run_among":
            game.note("among", *point)
        elif do == "pull":
            game.note("pull", *point)
        elif do in ("talk", "blessing", "learn", "second_profession"):
            game.note("talk", *point)
        elif do == "walk_to":
            # Over the maps between them, whose exits the program finds
            arrive(action["map"])
        elif do in ("use", "loot"):
            game.note("use", *point)
        elif do == "blast":
            game.note("use", *point, tuple(action["past"]))
        elif do == "golem_bomb":
            game.note("use", tuple(action["charger"]))
        elif do == "follow":
            game.note("walk", *point, tuple(action["until"]))
        elif do == "flag":
            game.note("stay", *point)
        elif do == "mission":
            for goal in action["goals"]:
                game.name = goal["name"]
                game.note("fight", *map_points(goal.get("way", [])))
            if "map" in action:
                arrive(action["map"])
        elif do == "sweep":
            raise Over("it searches the map by itself")
    return game


map_points = lambda points: [tuple(it[:2]) for it in points]


def points_of(leg):
    return {tuple(it[1]) for it in leg["did"]}


def is_same(one, other):
    """Whether two legs are the same one in two rounds. What a bot does beside its way is not the same in each."""
    a, b = points_of(one), points_of(other)
    return one["map"] == other["map"] and one["town"] == other["town"] and len(a & b) >= 0.5 * max(len(a), len(b))


def tidy(game):
    """The legs of a way without what is there twice: what is only done before the first run, and the rounds after the first."""
    legs = []
    for leg in game.legs:
        # On the last map some look for a foe without a way
        if not leg["did"] and (leg is not game.legs[-1] or leg["is_outpost"]):
            continue
        leg = {"map": number_of(leg["map"]), "town": leg["is_outpost"], "did": leg["did"]}
        if legs and (legs[-1]["map"], legs[-1]["town"]) == (leg["map"], leg["town"]):
            legs[-1]["did"] += leg["did"]
        else:
            legs.append(leg)
    first = game.back and {"map": number_of(game.back["map"]), "points": game.back["points"]}
    # Some go in and out again by themselves
    if len(legs) > 3 and legs[0]["town"] and legs[2]["town"] and is_same(legs[0], legs[2]) and len(legs[1]["did"]) < 3:
        first = {"map": legs[1]["map"], "points": [it[1] for it in legs[1]["did"]]}
        legs = legs[2:]
    again = None
    for begin in range(len(legs)):
        for length in range(1, (len(legs) - begin) // 2 + 1):
            if all(is_same(legs[at], legs[at + length]) for at in range(begin, len(legs) - length)):
                again = begin
                legs = legs[: begin + length]
                break
        if again is not None:
            break
    return legs, first, again


def without_rounds(did):
    """What a leg does, without the rounds after the first, for a bot that does the same until all foes are dead."""
    for begin in range(min(len(did), 20)):
        for length in range(1, 40):
            rounds = (len(did) - begin) // length
            if rounds >= 4 and all(did[at] == did[at + length] for at in range(begin, begin + (rounds - 1) * length)):
                return did[: begin + length] + without_rounds(did[begin + rounds * length :])
    return did


def steps_of(did):
    """One after the other, with all that is done under the same name together."""
    steps = []
    for do, point, name in did:
        # The number of a round says nothing about what happens in it
        name = "" if re.fullmatch(r"Round \d+", name or "") else name
        if not steps or steps[-1]["name"] != (name or ""):
            steps.append({"name": name or "", "parts": []})
        parts = steps[-1]["parts"]
        if parts and parts[-1]["do"] == do and parts[-1]["points"][-1] == point:
            continue
        # A walk has many points, and everything else happens at one
        if parts and parts[-1]["do"] == do and do in ("walk", "fight"):
            parts[-1]["points"].append(point)
        else:
            parts.append({"do": do, "points": [point]})
    return steps


def member(it, hero=None):
    return {"hero": hero, "profession": it.get("profession") or "", "build": it.get("build") or "", "gear": it["equipment"] if isinstance(it.get("equipment"), dict) else None}


def mark_of(key, bot):
    """Changes with the files of a bot, so that a test finds out which routes are old. Windows ends lines in another way."""
    file = BOTS / f"{key}.json"
    texts = [it.read_text() for it in (file, *([file.with_name(bot["script"])] if "script" in bot else []))]
    return hashlib.sha256("".join(texts).encode()).hexdigest()[:10]


def kind_of(key, bot):
    """The missions of the story belong to the campaign. All others are played for what they give, as a farm is."""
    folder = key.split("/")[0]
    if folder == "campaign" or "story" in bot:
        return "campaign"
    return "vanquish" if any(it["do"] == "check_vanquished" for it in bot.get("actions", [])) else "farm"


CLASSES = "Warrior Ranger Monk Necromancer Mesmer Elementalist Assassin Ritualist Paragon Dervish".split()
# Quests whose constant is not what the wiki calls them
QUESTS_CALLED = {
    "CROSSING_THE_DESOLATION_FROM_LONAI": "Crossing the Desolation",
    "MINION_GONE_WILD": "Minions Gone Wild",
    "MYSTERIOUS_MESSAGE_NIGHTFALL": "Mysterious Message",
    "TAKE_THE_SHORTCUT": "Take the Shortcut (Skip Tutorial)",
    "THE_TIME_IS_NIGH1": "The Time is Nigh",
    "THE_TIME_IS_NIGH2": "The Time is Nigh",
}

# The steps of the original for Eye of the North that play a quest with another name. All others there are called as their quest. What
# they are rewarded for says little: many quests begin and end in the middle of another one
PLAYED_IN_EOTN = {
    "0001": ["I Feel the Earth Move Under Cantha's Feet"],
    "0002": ["Against the Destroyers"],
    "0003": ["Against the Destroyers"],
    "0004": ["Northern Allies"],
    "0005": ["Tracking the Nornbear"],
    "0009": ["Vision of the Raven Spirit"],
    "0012": ["The Missing Vanguard"],
    "0014": ["The Dawn of Rebellion"],
    "0018": ["The Knowledgeable Asura"],
    "0021": ["Lab Space"],
    "0026": ["Heart of the Shiverpeaks"],
}


# The same for its missions, which the wiki counts as quests. Two of them begin with the quest before them
PLAYED_IN_THE_NORTH = {
    "missions/eye_of_the_north/against_the_charr": ["Search for the Ebon Vanguard", "Against the Charr"],
    "missions/eye_of_the_north/blood_washes_blood": ["Flames of the Bear Spirit", "Blood Washes Blood"],
    "missions/eye_of_the_north/golem": ["Genius Operated Living Enchanted Manifestation"],
}


def plain(name):
    return re.sub(r"[^a-z0-9]+", "", name.lower())


def story():
    """The quests and the missions of the wiki by their plain names, and which of them are in the story of a campaign."""
    with contextlib.closing(sqlite3.connect(f"file:{HOME / 'world/world.db'}?mode=ro", uri=True)) as db:
        named = db.execute("SELECT name, kind FROM wiki_quest").fetchall()
        main = {name for (name,) in db.execute("SELECT quest FROM wiki_main_quest")}
    quests, missions = {}, {}
    # Two quests can have the same name. The one of the story counts
    for name, kind in sorted(named, key=lambda it: it[0] in main):
        known = missions if kind == "Mission" else quests
        known[plain(re.sub(r" \((\w+ )?quest\)$", "", name))] = name
        # With its campaign it is called TO_THE_RESCUE_FACTIONS and To the Rescue (Factions quest)
        known.setdefault(plain(name), name)
    return quests, missions, main


QUESTS, MISSIONS, MAIN = story()


def quest_of(constant):
    """What the wiki calls a quest of a dialog. `None` if it has no page, or the dialog only has its number."""
    if not isinstance(constant, str):
        return None
    name = plain(QUESTS_CALLED.get(constant, constant))
    # Some have a constant for each class
    tries = [f"{name}quest", name, f"the{name}", f"an{name}", *(name.removesuffix(it.lower()) for it in CLASSES if name.endswith(it.lower()))]
    return next((QUESTS[it] for it in tries if it in QUESTS), None)


def quests_of_mission(key, bot):
    """The same for the bot of a mission."""
    names = [plain(it) for it in PLAYED_IN_THE_NORTH.get(key, [bot["name"]])]
    return [MISSIONS.get(it) or QUESTS[it] for it in names]


def quests_of(file, step):
    """The quests and missions that a step of the campaign plays, as the wiki calls them."""
    index, campaign, *_ = file.stem.split("_", 3)
    # A farm for points, until the quest of this name has enough of them
    if "bot" in step and "until_points" not in step:
        bot = (file.parent / step["bot"]).resolve()
        return quests_of_mission(bot.relative_to(BOTS).with_suffix("").as_posix(), json.loads(bot.read_text()))
    if campaign == "EotN":
        return [QUESTS[plain(it)] for it in PLAYED_IN_EOTN.get(index, [step["name"]])]
    if "by_hand" in step:
        names = [plain(it) for it in step["by_hand"]]
        return [it for name in names if (it := MISSIONS.get(name) or QUESTS.get(name))]
    # A farm and other steps that are played in this one have no actions
    answers = [it for action in step.get("actions", []) for it in action.get("dialogs", []) if isinstance(it, dict)]
    # A step that only takes a quest leaves it to the next one
    named = [quest for it in answers for do, quest in it.items() if do in ("go_on", "reward")]
    found = [QUESTS.get(plain(f"{step['name']} {campaign} quest")) or QUESTS.get(plain(step["name"])), *map(quest_of, named)]
    return list(dict.fromkeys(it for it in found if it))


def of_campaign(key, step):
    """What the page of the campaign has to know of a route: its quests, for which class it is, and what it comes before in the story if
    it is only on the way, such as a side quest."""
    if key.startswith("missions/"):
        return {"quests": [slug(it) for it in quests_of_mission(key, step)]}
    file = BOTS / f"{key}.json"
    index, campaign, who, _ = file.stem.split("_", 3)
    quests = quests_of(file, step)
    told = {"quests": [slug(it) for it in quests]}
    if who in CLASSES:
        told["profession"] = who.lower()
    if not MAIN.intersection(quests):
        for later in sorted(file.parent.glob(f"*_{campaign}_*.json")):
            next_one = [it for it in quests_of(later, json.loads(later.read_text())) if it in MAIN]
            if later.name > file.name and next_one:
                told["before"] = slug(next_one[0])
                break
    return told


def which_of_same_name(key):
    """The number of a step of the campaign that comes again later in it, such as a visit to the same shops."""
    folder, _, name = key.rpartition("/")
    index, _, same = name.partition("_")
    return index if folder == "campaign" and len(list(BOTS.glob(f"campaign/*_{same}.json"))) > 1 else ""


def told(key, bot, game, name=None):
    legs, first, again = tidy(game)
    party = bot.get("party", {})
    heroes = party.get("heroes", []) if party.get("team") == "bot" else []
    mode = bot.get("mode", "user")
    campaign = of_campaign(key, bot) if kind_of(key, bot) == "campaign" else {}
    return {
        "id": slug(" ".join([name or bot["name"], campaign.get("profession", ""), which_of_same_name(key)])),
        "file": key,
        "of": mark_of(key, bot),
        "kind": kind_of(key, bot),
        "name": name or bot["name"],
        "about": bot.get("description") or bot.get("note") or "",
        **({"gives": bot["gives"]} if "gives" in bot else {}),
        **campaign,
        "minutes": bot.get("duration"),
        "mode": None if mode == "user" else mode,
        "start": number_of(bot["start"]) if bot["start"] != "here" else None,
        "players": [member(it) for it in bot.get("player", [])],
        "heroes": [member(it, it["hero"][0] if isinstance(it.get("hero"), list) else it.get("hero")) for it in heroes],
        "size": 1 if party.get("team") == "none" else len(heroes) + 1 if heroes else party.get("size"),
        "first": first,
        "again": again,
        "legs": [{"map": leg["map"], "town": leg["town"], "steps": steps_of(without_rounds(leg["did"]))} for leg in legs],
    }


slug = lambda name: re.sub(r"[^a-z0-9]+", "-", name.lower().replace("'", "")).strip("-")

# Places that a script only goes to after a fight that this game cannot have, by their names in it
AFTERWARDS = {
    "farms/outcast_halcyon": [("The quest of Rion", "talk", "RION"), ("Holding out against the waves", "walk", "TO_HOLD"), ("Picking up the loot", "walk", "TO_LOOT")],
}
# Each of these goes somewhere else, so they are ways of their own. All other variants go the same way
VARIANTS = {"farms/elite_tomes": None}
# The part of a script that has a way, for one that begins with something else
ONLY = {"missions/underworld_plains_trainer": "In the Underworld"}
# What it does depends on the level of the character
LEVELS = {"titles/ldoa": (1, 5, 12)}


def constant(script, name):
    tree = ast.parse(script.read_text())
    values = {it.targets[0].id: it.value for it in tree.body if isinstance(it, ast.Assign) and isinstance(it.targets[0], ast.Name)}
    names = {}
    for key, value in values.items():
        with contextlib.suppress(Exception):
            names[key] = eval(compile(ast.Expression(value), "", "eval"), {"__builtins__": {}}, names)
    return names[name]


def routes_of(file):
    """All routes of one bot, and nothing for one without a way."""
    return list(read(file))


def read(file):
    folder = file.relative_to(BOTS).parts[0]
    key = file.relative_to(BOTS).with_suffix("").as_posix()
    bot = json.loads(file.read_text())
    # The campaign plays missions with their bots, which are there by themselves, and quests that nobody plays have no way
    if folder not in FOLDERS or key in WITHOUT_WAY or not ("script" in bot or "actions" in bot or "ways" in bot):
        return
    # Each begins in another town, with a quest of its own
    for place, way in enumerate(bot.get("ways", [])):
        use = {**bot, **way}
        takes = [it["take"] for action in way["actions"] for it in action.get("dialogs", []) if isinstance(it, dict) and "take" in it]
        is_first = place == 0 and bot.get("only_for") != "guests"
        yield told(key, use, play_actions(use), None if is_first else quest_of(takes[0])), 1, 1, set()
    if "ways" in bot:
        return
    if "script" not in bot:
        yield told(key, bot, play_actions(bot)), 1, 1, set()
        return
    for variant in [None, *[it["name"] for it in bot.get("variants", [])]] if key in VARIANTS else [ONLY.get(key)]:
        use = {**bot, **next((it for it in bot.get("variants", []) if it["name"] == variant), {}), "name": bot["name"]}
        script = file.with_name(use["script"])
        game, seen, written, missing = best_of(use, script, number_of, variant, LEVELS.get(key, (1,))[0])
        for level in LEVELS.get(key, ())[1:]:
            game.legs += best_of(use, script, number_of, variant, level)[0].legs
        for name, do, place in AFTERWARDS.get(key, ()):
            points = constant(script, place)
            game.name = name
            game.note(do, *(points if isinstance(points, list) else [points]))
        is_own = variant and key in VARIANTS
        yield told(key, use, game, f"{bot['name']}, {variant}" if is_own else None), seen, written, missing


# The pages of the wiki, where they are not called as the constants of the bots
CALLED = {
    "ASSAULT_THE_STRONGHOLD": "Assault on the Stronghold",
    "AUSPICIOUS_BEGINNINGS": "Auspicious Beginnings",
    "BAD_TIDE_RISING_KAMADAN_EXPLORABLE": "Kamadan, Jewel of Istan",
    "CHUURHIR_FIELDS": "Churrhir Fields",
    "DROKNARS_FORGE_EXPLORABLE": "Droknar's Forge",
    "KAINENG_A_CHANCE_ENCOUNTER": "A Chance Encounter",
    "SNOWMEN_LAIR": "Secret Lair of the Snowmen",
    "TUNNELS_BELOW_CANTHAA": "Tunnels below Cantha",
    "TUNNELS_OF_THE_FORSAKEN": "Tunnels of the Forsaken",
    "WARBANDS_OF_BROTHERS": "Warband of Brothers",
    "WARBANDS_TRAINING": "Warband Training",
}
# GWA2_ID_Maps.au3: from ID_HALL_OF_MONUMENTS to ID_EPILOGUE
MISSIONS_OF_EYE_OF_THE_NORTH = range(646, 711)


def names_of(maps):
    """The names of the maps that the website does not have, because nobody has recorded them, and where they are."""
    plain = lambda name: re.sub(r"[^a-z0-9]+", " ", re.sub(r"['’.]", "", name.lower())).strip()
    with contextlib.closing(sqlite3.connect(f"file:{HOME / 'world/world.db'}?mode=ro", uri=True)) as db:
        known = {plain(name): name for (name,) in db.execute("SELECT name FROM location")}
        there = {id for (id,) in db.execute("SELECT id FROM map")}
        places = "SELECT l.name, r.name, r.campaign FROM area a JOIN location l ON l.id = a.location JOIN region r ON r.id = a.region ORDER BY a.id DESC"
        regions = {name: (region, campaign) for name, region, campaign in db.execute(places)}
    with contextlib.closing(sqlite3.connect(f"file:{HOME / 'world/ground.db'}?mode=ro", uri=True)) as db:
        there |= {id for (id,) in db.execute("SELECT map FROM map_place")}
    named = {}
    for name, id in IDS.items():
        if id not in maps or id in there or id in OUTPOSTS or id in named:
            continue
        name, _, level = name.partition("_LVL_")
        called = CALLED.get(name) or known.get(plain(name))
        if not called:
            raise SystemExit(f"What is {name} called? Look it up in the wiki, and add it to CALLED")
        # The lists of the regions do not have the missions
        region, campaign = regions.get(called, (None, "Eye of the North" if id in MISSIONS_OF_EYE_OF_THE_NORTH else None))
        named[id] = {"name": f"{called}, level {level}" if level else called, "region": region, "campaign": campaign}
    return dict(sorted(named.items()))


if __name__ == "__main__":
    wanted = sys.argv[1:]
    files = [BOTS / f"{it}.json" for it in wanted] or sorted(BOTS.rglob("*.json"))
    routes = []
    with multiprocessing.Pool() as pool:
        found = pool.map(routes_of, files, chunksize=1)
    for route, seen, written, missing in itertools.chain(*found):
        # Some only do something in the shops of their outpost
        if not route["legs"]:
            continue
        routes.append(route)
        maps = " ".join(f"{it['map']}{'*' if it['town'] else ''}:{sum(len(part['points']) for step in it['steps'] for part in step['parts'])}" for it in route["legs"])
        print(f"{route['file']} ({route['kind']}): {seen}/{written} of the places, {maps}{' first ' + str(route['first']['map']) if route['first'] else ''}{' again from ' + str(route['again']) if route['again'] is not None else ''}")
        if wanted:
            print(json.dumps(route, indent=1))
            print("not on the way:", sorted(missing))
    if not wanted:
        line = lambda it: json.dumps(it, ensure_ascii=False, separators=(",", ":"))
        used = {leg["map"] for it in routes for leg in it["legs"]} | {it["first"]["map"] for it in routes if it["first"]}
        text = ",\n".join(map(line, routes))
        OUT.write_text(f'{{"maps":{line(names_of(used))},"routes":[\n{text}\n]}}\n')
        walked = subprocess.run(["cargo", "run", "-q", "-p", "mcp", "--release", "--", "ways", str(OUT)], cwd=HOME, stdout=subprocess.PIPE, check=True)
        WAYS.write_bytes(walked.stdout)
