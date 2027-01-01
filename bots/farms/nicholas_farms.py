"""Finds the best farm for an item in world/world.db. Used by nicholas_the_traveler.py.

It reads which foes drop the item, and where they live:

- On maps that were recorded, the places of all groups are known. The farm is the groups that are worth the way, the nearest first.
- On other maps only the wiki says which kinds of foes live there. The farm is the whole map, and its worth is a guess: as many of its
  foes drop the item as of its kinds.

Farms are compared by the time until the character has enough. What the bot itself has measured on a map counts more with each trip.
"""

import contextlib
import math
import re
import sqlite3
from typing import NamedTuple

# Units per second: https://wiki.guildwars.com/wiki/Movement_speed
SPEED = 288
# From 33 recorded vanquishes: they took as long as 2.5 times the straight way from group to group, and 3 seconds for each foe. That is
# with the way around walls, the foes on the way, looting and resting
DETOUR = 2.5
SECONDS_PER_FOE = 3
# Until the next map has loaded
SECONDS_PER_MAP = 17
# Back to the outpost, and ready to leave it again
SECONDS_IN_TOWN = 40
# That a foe drops its trophy. https://wiki.guildwars.com/wiki/Loot: everyone in the party has the same chance to get it, and what a
# hero gets does not lie on the ground. In 85 recordings, it was 1 to 2.5 % in a party of 8, and 3 to 7 % in a party of 4
CHANCE = 0.16
# What the bot has measured on a map counts as much as this estimate once it took the time in which so many pieces should have come
TRUST = 2
# Foes of a map for which the wiki names no number. Most have between 100 and 250
USUAL_FOES = 150
# So much better than another map with the same foes is one that players have written down as a farm
KNOWN_BONUS = 2


# Maps whose name in the program is another one than that of the wiki
OTHER_NAMES = {
    "Archipelagos": 198,
    "Ascalon Foothills": 103,
    "Cliffs of Dohjok": 432,
    "Lahtenda Bog": 484,
    "Melandru's Hope": 201,
    "Plains of Jarin": 430,
    "Tahnnakai Temple": 269,
    "The Floodplain of Mahnkelon": 384,
    "The Underworld": 72,
}


class Group(NamedTuple):
    x: float
    y: float
    # In one visit, on average
    foes: float
    droppers: float
    # The kinds of those, by their number in the game
    models: frozenset[int]


class Farm(NamedTuple):
    map: int
    outpost: int
    # Groups to go to, in this order. Without any, the whole map
    places: tuple[tuple[float, float], ...]
    models: frozenset[int]
    # For one trip, with the way there
    seconds: float
    droppers: float
    # Pieces of the item that one trip should give
    pieces: float
    # Until there are enough, with what earlier trips gave
    seconds_needed: float


class Way(NamedTuple):
    outpost: int
    # Maps on the way, without the outpost
    maps: int
    # In straight lines through them
    distance: float
    # Where the party comes in, if that is known
    arrive: tuple[float, float] | None
    party: int

    @property
    def seconds(self):
        return self.maps * SECONDS_PER_MAP + self.distance * DETOUR / SPEED


class Trade(NamedTuple):
    """Someone who gives an item for others, or sells it."""

    npc: str
    places: tuple[str, ...]
    gold: int | None
    # Names of items, and how many of them
    costs: tuple[tuple[str, int], ...]


def key(name):
    """The same for all ways to write the name of a map."""
    return re.sub(r"[^a-z0-9]|explorable$", "", name.lower())


class Database:
    def __init__(self, path):
        self.file = sqlite3.connect(f"{path.resolve().as_uri()}?mode=ro", uri=True)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.file.close()

    def rows(self, query, *values):
        with contextlib.closing(self.file.execute(query, values)) as rows:
            return rows.fetchall()

    def maps(self, areas):
        """The names of areas in the wiki, by the number of the map. `areas` are the names in the program by the same."""
        # A mission and an explorable area can have the same name, such as The Eternal Grove. The explorable one is the farm
        by_kind = sorted(areas.items(), key=lambda area: area[1].lower().endswith("explorable"))
        numbers = {key(name): map for map, name in by_kind}
        names = self.rows(
            "SELECT DISTINCT l.name FROM area a JOIN location l ON l.id = a.location WHERE a.type = 'Explorable area'"
        )
        found = {OTHER_NAMES.get(name, numbers.get(key(name))): name for (name,) in names}
        return {map: name for map, name in found.items() if map in areas}

    def model(self, item):
        """Its number in the game. None if it is not known."""
        rows = self.rows("SELECT model FROM wiki_item WHERE name = ? COLLATE NOCASE", item)
        return rows[0][0] if rows else None

    def droppers(self, item):
        """Foes that drop it: their numbers, and under which condition."""
        return dict(
            self.rows(
                "SELECT d.foe, d.only_if FROM wiki_drop d JOIN wiki_item i ON i.id = d.item"
                " WHERE i.name = ? COLLATE NOCASE",
                item,
            )
        )

    def trades(self, item, kind):
        """`kind` is "collector", "sells" or "crafts"."""
        wares = self.rows(
            "SELECT n.id, w.place, n.name, w.gold, (SELECT group_concat(l.name, '|') FROM wiki_npc_location at"
            " JOIN location l ON l.id = at.location WHERE at.npc = n.id)"
            " FROM wiki_npc_ware w JOIN wiki_npc n ON n.id = w.npc WHERE w.name = ? COLLATE NOCASE AND w.kind = ?"
            " ORDER BY n.name",
            item,
            kind,
        )
        costs = "SELECT item, amount FROM wiki_npc_ware_cost WHERE npc = ? AND place = ? ORDER BY item"
        return [
            Trade(name, tuple((where or "?").split("|")), gold, tuple(self.rows(costs, npc, place)))
            for npc, place, name, gold, where in wares
        ]

    def recorded(self, droppers):
        """Groups by the map, for maps on which someone was met that drops it."""
        foes = self.rows(
            "SELECT g.map, g.id, g.x, g.y, 1.0 * g.seen / g.visits, f.foe, f.model, s.level"
            " FROM spawn_group g JOIN spawn s ON s.spawn_group = g.id JOIN seen_foe f ON f.model = s.seen_foe"
        )
        groups = {}
        for map, group, x, y, share, foe, model, level in foes:
            drops = foe in droppers and fits_level(droppers[foe], level)
            before = groups.setdefault(map, {}).get(group, Group(x, y, 0, 0, frozenset()))
            groups[map][group] = before._replace(
                foes=before.foes + share,
                droppers=before.droppers + share * drops,
                models=before.models | ({model} if drops else set()),
            )
        return {
            map: [group for group in found.values() if group.droppers]
            for map, found in groups.items()
            if any(group.droppers for group in found.values())
        }

    def areas(self, droppers):
        """Areas in which one lives that drops it: name, foes in all, and how many of those should drop it."""
        rows = self.rows(
            "SELECT a.id, l.name, a.vanquish, r.name, r.campaign, af.foe FROM area a JOIN location l ON l.id = a.location"
            " JOIN area_foe af ON af.area = a.id LEFT JOIN region r ON r.id = a.region"
            " WHERE a.type = 'Explorable area' AND af.boss = 0 AND af.only_if IS NULL"
        )
        areas = {}
        for area, name, foes, region, campaign, foe in rows:
            kinds = areas.setdefault(area, (name, foes or USUAL_FOES, {}))[2]
            kinds[foe] = foe in droppers and fits_place(droppers[foe], (name, region, campaign), self.places)
        return [
            (name, foes, foes * sum(kinds.values()) / len(kinds))
            for name, foes, kinds in areas.values()
            if any(kinds.values())
        ]

    @property
    def places(self):
        """Names of all regions and campaigns."""
        return {key(name) for row in self.rows("SELECT name, campaign FROM region") for name in row}


def fits_level(condition, level):
    """Conditions are such as "level 20", "levels 6 (23) and 10 (24)", "Ascalon", "in Echovald Forest" and "during Winds of Change"."""
    if condition is None:
        return True
    if condition.startswith("during"):
        return False
    return not condition.startswith("level") or str(level) in re.findall(r"\d+", condition)


def fits_place(condition, names, places):
    if condition is None:
        return True
    if condition.startswith("during"):
        return False
    wanted = key(condition.removeprefix("in "))
    return wanted not in places or wanted in {key(name) for name in names if name}


def round_of(groups, start):
    """All of them from the nearest to the next nearest, each with the seconds from the one before, with its fight."""
    left, here = list(groups), start
    while left:
        nearest = min(left, key=lambda group: math.dist(here, group[:2]))
        left.remove(nearest)
        yield nearest, math.dist(here, nearest[:2]) * DETOUR / SPEED + nearest.foes * SECONDS_PER_FOE
        here = nearest[:2]


class Finder:
    """`maps` are those of `Database.maps`, `way_to` gives the `Way` to a map or None, and `measured` has the seconds and pieces of
    earlier trips by the map."""

    def __init__(self, database, maps, way_to, measured=None):
        self.database = database
        self.numbers = {name: map for map, name in maps.items()}
        self.way_to = way_to
        self.measured = measured or {}

    def farms(self, item, needed, known=()):
        """All farms for an item, the best one first. `known` are maps that players go to."""
        droppers = self.database.droppers(item)
        if not droppers:
            return []
        recorded = self.database.recorded(droppers)
        farms = [self.recorded_farm(map, groups, needed) for map, groups in recorded.items()]
        for name, foes, dropping in self.database.areas(droppers):
            map = self.numbers.get(name)
            if map is not None and map not in recorded:
                farms.append(self.whole_map(map, foes, dropping * (KNOWN_BONUS if map in known else 1), needed))
        found = [farm for farm in farms if farm is not None]
        return sorted(found, key=lambda farm: (farm.seconds_needed, farm.map))

    def recorded_farm(self, map, groups, needed):
        """Those of its groups with which it takes the shortest time."""
        way = self.way_to(map)
        if way is None:
            return None
        best, places, models = None, [], frozenset().union(*(group.models for group in groups))
        seconds, droppers = way.seconds + SECONDS_IN_TOWN, 0
        for group, more in round_of(groups, way.arrive or groups[0][:2]):
            places.append(group[:2])
            seconds += more
            droppers += group.droppers
            farm = self.farm(map, way, tuple(places), models, seconds, droppers, needed)
            if best is None or farm.seconds_needed < best.seconds_needed:
                best = farm
        return best

    def whole_map(self, map, foes, droppers, needed):
        way = self.way_to(map)
        if way is None:
            return None
        # As long for each foe as a vanquish, with the way
        seconds = way.seconds + SECONDS_IN_TOWN + foes * 11
        return self.farm(map, way, (), frozenset(), seconds, droppers, needed)

    def farm(self, map, way, places, models, seconds, droppers, needed):
        pieces = droppers * CHANCE / way.party
        took, got = self.measured.get(map, (0, 0))
        each = (TRUST * seconds / pieces + took) / (TRUST + got)
        return Farm(map, way.outpost, places, models, seconds, droppers, pieces, max(seconds, needed * each))
