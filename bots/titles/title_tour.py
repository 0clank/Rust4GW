"""Goes from map to map and does on each what the titles Vanquisher and Cartographer still need.

Ported from src/titles/TitleTour.au3 of BotsHub, Apache License 2.0, with the uncovering of the world map from
src/auto/AutoSweep.au3. Changed: written in Python for Rust4GW. Recorded missions are not played, only listed: the repository of
the original has no recording.

Used by vanquisher.py, cartographer.py and cartographer_vanquish.py. How it works:

- What is left to do is read from the game: vanquished areas, and uncovered squares of the world map.
- The game does not say where an exit leads. The bot learns it by going through. An exit that it has not taken yet is tried when
  it is close to a map that is left to do, on the world map.
- Each step goes to the cheapest thing to do: a map that is known to be a few exits away, or an exit to try.

What it learns is in three notes in conf/notes, and saved at once:

- title_routes: the exits of each map as [x, y, x and y on the world map, map behind it or 0].
- title_squares: the squares that can be uncovered from a map, and those of them that were missed although it was searched.
- title_skipped: maps that have failed too often, which are always left out, and how often others have failed.
"""

import heapq
import math
import time
from typing import NamedTuple

import gw

AREA = "area"
TOWN = "town"
MISSION = "mission"
KINDS = {
    "explorable": AREA,
    "city": TOWN,
    "outpost": TOWN,
    "mission_outpost": MISSION,
    "cooperative_mission": MISSION,
}
VANQUISH = "vanquish"
EXPLORE = "explore"

# Variants of the bots. Without one, all campaigns
CAMPAIGNS = {
    "Prophecies": "prophecies",
    "Factions": "factions",
    "Nightfall": "nightfall",
    "Eye of the North": "eye_of_the_north",
}


class Continent(NamedTuple):
    name: str
    # The campaign it is named after
    campaign: str
    title: int


# Eye of the North is on the continent of Prophecies
CONTINENTS = [
    Continent("kryta", "Prophecies", 1),
    Continent("cantha", "Factions", 2),
    Continent("elona", "Nightfall", 18),
]
CONTINENT_OF = {
    "prophecies": "kryta",
    "factions": "cantha",
    "nightfall": "elona",
    "eye_of_the_north": "kryta",
}

# During festivals these towns are other maps. They count as the town: they have its place on the world map and its exits
FESTIVAL_TOWNS = {
    "LIONS_ARCH": ["LIONS_ARCH_HALLOWEEN", "LIONS_ARCH_WINTERSDAY", "LIONS_ARCH_CANTHANS_NEW_YEAR"],
    "ASCALON_CITY": ["ASCALON_CITY_WINTERSDAY"],
    "DROKNARS_FORGE": ["DROKNARS_FORGE_HALLOWEEN", "DROKNARS_FORGE_WINTERSDAY"],
    "TOMB_OF_THE_PRIMEVAL_KINGS": ["TOMB_OF_THE_PRIMEVAL_KINGS_HALLOWEEN"],
    "SHING_JEA_MONASTERY": ["SHING_JEA_MONASTERY_DRAGON_FESTIVAL", "SHING_JEA_MONASTERY_CANTHAN_NEW_YEAR"],
    "KAINENG_CENTER": ["KAINENG_CENTER_ANNIVERSARY_AND_DRAGON_FESTIVAL"],
    "KAMADAN_JEWEL_OF_ISTAN": [
        "KAMADAN_JEWEL_OF_ISTAN_HALLOWEEN",
        "KAMADAN_JEWEL_OF_ISTAN_WINTERSDAY",
        "KAMADAN_JEWEL_OF_ISTAN_CANTHAN_NEW_YEAR",
    ],
    "EYE_OF_THE_NORTH": ["EYE_OF_THE_NORTH_WINTERSDAY"],
}
# From The Catacombs to Ascalon Academy, and from Green Hills County to Fort Ranik
PRE_SEARING = [*range(145, 152), *range(160, 167)]
# Talmark Wilderness, as it is during the War in Kryta
TALMARK_IN_THE_WAR = 837

# Costs of a step. An exit costs 1
TRAVEL_COST = 1.5
SMALL_PARTY_COST = 0.25
UNKNOWN_COST = 1
# So many units of the world map cost as much as an exit, when it is guessed where an unknown exit leads
DISTANCE_COST = 75
# An exit is tried when a map that is left is closer than this on the world map
EXIT_REACH = 96
# The same for going to an outpost that was not seen yet
OUTPOST_REACH = 400

# Failures on a map before it is left out. They add up over the runs
MOST_FAILURES = 2
FREE_SLOTS = 5
# Outposts of a continent that are tried
CONTINENT_TRIES = 3
# After an exit, one this close to the player leads back
BACK_REACH = 3000

# As in the area search: time for one map, and how often the places that could not be reached are tried again
MAP_LIMIT = 3 * 60 * 60
RETRIES = 2
# Walks to a square that end beside it, before it is left for later
SQUARE_FAILURES = 3
SQUARE_SIZE = 32

ROUTES = "title_routes"
SQUARES = "title_squares"
SKIPPED = "title_skipped"


def run(vanquish, explore):
    if gw.map.id() in PRE_SEARING:
        raise gw.Refused("this is not possible in pre-Searing Ascalon")
    tour = Tour(vanquish, explore, CAMPAIGNS.get(gw.variant()))
    if explore:
        tour.go_through_continents()
    else:
        tour.go_through_maps()
    if not tour.has_tried:
        # Otherwise it would begin again and again
        raise gw.Refused("nothing is left to do that the bot can get to. The log says what is not done")


class Place:
    """A map of the game."""

    def __init__(self, area, kind):
        self.id = area.id
        self.name = area.name or f"map {area.id}"
        self.kind = kind
        self.campaign = area.campaign
        self.continent = area.continent
        self.is_vanquishable = area.is_vanquishable
        self.party = area.party_limit or 0
        self.rectangle = area.rectangle
        # All in its rectangle, from whichever map they can be uncovered
        self.squares = area.squares()

    def distance_to(self, x, y):
        left, top, right, bottom = self.rectangle
        return math.hypot(max(0, left - x, x - right), max(0, top - y, y - bottom))


class Step(NamedTuple):
    # The outpost to travel to, or None
    travel: int | None
    # Otherwise the exit to take, by its number
    exit: int | None
    text: str


class Tour:
    def __init__(self, vanquish, explore, campaign):
        self.vanquish = vanquish
        self.explore = explore
        self.campaign = campaign
        # The one that is uncovered now
        self.continent = None

        self.town_of_version = {}
        self.version_today = {}
        for name, versions in FESTIVAL_TOWNS.items():
            town = gw.world.area(f"{name}_DEFAULT").id
            self.version_today[town] = gw.world.area(name).id
            for version in versions:
                self.town_of_version[gw.world.area(version).id] = town
        self.places = {area.id: Place(area, self.kind_of(area)) for area in gw.world.areas()}

        # By map ID as a text, as in the notes
        self.exits = gw.notes.load(ROUTES, {})
        self.squares = gw.notes.load(SQUARES, {})
        self.skipped = gw.notes.load(SKIPPED, {})
        self.tell_skipped()

        # Only in this run
        self.done = set()
        self.has_tried = False
        self.closed_outposts = set()
        self.closed_exits = set()
        # The player cannot go on from this map: it has failed there, or the mode is wrong
        self.must_travel = False
        self.current = None
        # The town in which mode and party are right
        self.ready_in = None
        self.vanquished = set()
        self.unlocked = set()
        self.to_uncover = set()

    # Maps

    def kind_of(self, area):
        """None for maps that do not count."""
        if area.id in PRE_SEARING or area.id in self.town_of_version or area.id == TALMARK_IN_THE_WAR:
            return None
        if not area.is_on_world_map or area.is_pvp or area.rectangle is None or area.continent == "battle_isles":
            return None
        return KINDS.get(area.kind)

    def here(self):
        """The map the player is on. For the festival version of a town, the town."""
        id = gw.map.id()
        return self.town_of_version.get(id, id)

    def name(self, id):
        return self.places[id].name if id in self.places else f"map {id}"

    def read_progress(self):
        self.vanquished = gw.world.vanquished()
        self.unlocked = gw.world.unlocked()
        if self.explore and self.continent:
            self.to_uncover = gw.world.to_uncover()

    def can_travel_to(self, id):
        if self.places[id].kind not in (TOWN, MISSION) or id in self.closed_outposts:
            return False
        return id in self.unlocked or self.version_today.get(id) in self.unlocked

    def is_in_campaign(self, place):
        """What belongs to no campaign goes with Prophecies."""
        campaign = "prophecies" if place.campaign == "core" else place.campaign
        return self.campaign in (None, campaign)

    def needs(self, id):
        return self.needs_vanquish(id) or self.needs_exploration(id)

    def is_over(self, what, id):
        return (what, id) in self.done or str(id) in self.skipped.get(what, {})

    def needs_vanquish(self, id):
        place = self.places.get(id)
        if not self.vanquish or place is None or place.kind != AREA or not place.is_vanquishable:
            return False
        if self.explore and place.continent != self.continent:
            return False
        # Eye of the North has no Vanquisher title: only when asked for
        if place.campaign == "eye_of_the_north" and self.campaign is None:
            return False
        return self.is_in_campaign(place) and not self.is_over(VANQUISH, id) and id not in self.vanquished

    def needs_exploration(self, id):
        place = self.places.get(id)
        if not self.explore or place is None or place.kind is None or place.continent != self.continent:
            return False
        if not self.is_in_campaign(place) or self.is_over(EXPLORE, id):
            return False
        if place.kind == AREA:
            # Versions of areas that are only there during quests: only if the bot happened to get there
            if not place.is_vanquishable and str(id) not in self.squares:
                return False
        elif not self.can_travel_to(id) and self.current != id:
            return False
        return bool(self.squares_left(id))

    def squares_left(self, id):
        """Those known from a visit, otherwise all in the rectangle of the map."""
        known = self.squares.get(str(id))
        if known is None:
            return self.places[id].squares & self.to_uncover
        return (pairs(known["squares"]) - pairs(known["missed"])) & self.to_uncover

    # The tour

    def go_through_continents(self):
        for continent in CONTINENTS:
            if self.campaign and CONTINENT_OF[self.campaign] != continent.name:
                continue
            self.continent = continent.name
            self.must_travel = False
            is_eye = self.campaign == "eye_of_the_north"
            gw.info(f"Uncovering {'Eye of the North' if is_eye else continent.campaign}")
            if not self.vanquish and not is_eye and gw.party.is_title_maxed(continent.title):
                gw.info(f"The Cartographer title of {continent.campaign} is complete already")
                continue
            if not self.go_to_continent():
                gw.warn(f"There is no unlocked outpost to go to in {continent.campaign}, leaving it out")
                continue
            self.go_through_maps()
            self.tell_missions()

    def go_to_continent(self):
        """Travels to one of its outposts, unless the player is there: the game only knows the world map of one continent."""
        gw.map.wait_loaded()
        here = self.places.get(self.here())
        if here and here.continent == self.continent:
            return True
        self.vanquished, self.unlocked = gw.world.vanquished(), gw.world.unlocked()
        outposts = [
            place
            for place in self.places.values()
            if place.continent == self.continent and 1 <= place.party <= 8 and self.can_travel_to(place.id)
        ]
        # The larger towns first
        outposts.sort(key=lambda place: (-place.party, place.id))
        return any(self.travel(place.id) for place in outposts[:CONTINENT_TRIES])

    def go_through_maps(self):
        """Until nothing is left that the bot can get to."""
        while True:
            gw.map.wait_loaded()
            if gw.items.free_slots() < FREE_SLOTS:
                self.prepare()
            is_in_town = gw.map.is_outpost()
            if is_in_town:
                self.must_travel = False
                if self.ready_in != gw.map.id():
                    self.prepare()
                    # It can be another town now
                    continue
            else:
                self.ready_in = None
                if self.vanquish and not gw.party.is_hard_mode():
                    self.must_travel = True
            here = self.current = self.here()
            self.learn_map(here)
            self.read_progress()

            if not self.must_travel and self.needs(here):
                if not self.do_map(here) and not gw.map.is_outpost():
                    self.must_travel = True
                continue
            step = self.plan(here)
            if step is None:
                self.report()
                return
            gw.info(step.text)
            if step.travel:
                self.travel(step.travel)
            else:
                self.take_exit(here, step.exit)

    def prepare(self):
        """Bags, mode and party."""
        try:
            gw.travel.prepare_town(hard_mode=self.vanquish, free_slots=FREE_SLOTS)
        except gw.Error as error:
            if self.vanquish and gw.map.is_outpost() and not gw.party.is_hard_mode():
                raise gw.Refused(f"{error}") from None
            raise
        self.ready_in = gw.map.id() if gw.map.is_outpost() else None

    def do_map(self, id):
        """Vanquishes and explores it. True if it is done."""
        name = self.name(id)
        start = (gw.map.id(), gw.map.is_outpost())
        for what, is_needed in ((VANQUISH, self.needs_vanquish), (EXPLORE, self.needs_exploration)):
            if not is_needed(id):
                continue
            left = sum(self.needs(other) for other in self.places)
            number = len({done for _, done in self.done} - {id}) + 1
            gw.step(number, number + left - 1, f"{'Vanquishing' if what == VANQUISH else 'Exploring'} {name}")
            self.has_tried = True
            try:
                if what == VANQUISH:
                    check(gw.fight.sweep())
                else:
                    gw.info(f"Squares of the world map that are left to uncover: {len(self.squares_left(id))}")
                    self.uncover(start)
            except gw.Interrupted:
                gw.info("The user has changed the map")
                return False
            except gw.Error as error:
                # Raises an error too if the connection is lost, which is not the fault of the map
                gw.map.wait_loaded()
                reason = str(error)
                if (gw.map.id(), gw.map.is_outpost()) != start:
                    reason += ", out of the map before the end"
                elif what == VANQUISH:
                    reason += f", {gw.map.vanquish()[1]} foes left"
                self.note_failure(id, what, reason)
                return False
            # The game marks an area as vanquished a moment later
            self.done.add((what, id))
            self.read_progress()
            if what == EXPLORE:
                self.keep_missed(id)
        gw.info(f"{name} is done")
        return True

    def uncover(self, start):
        """Goes to all places of the map from which something is left to uncover."""
        until = gw.now() + MAP_LIMIT
        visited, unreached, failures = set(), set(), {}
        retries = RETRIES
        while True:
            if (gw.map.id(), gw.map.is_outpost()) != start:
                raise gw.Error("the player has left the map")
            if gw.now() > until:
                raise gw.Error("uncovering the map took too long")
            place = gw.world.place_to_uncover(visited | unreached)
            if place is None:
                if not unreached or not retries:
                    return
                retries -= 1
                gw.info(f"Trying the squares again that could not be reached: {len(unreached)}")
                unreached.clear()
                failures.clear()
                continue
            at, square = place
            try:
                check(gw.move.go_to(at))
            except (gw.PartyWiped, gw.Interrupted):
                raise
            except gw.Error as error:
                gw.info(f"{error}")
                unreached.add(square)
                continue
            if square_of(gw.agents.player()) == square:
                wait_until_uncovered(square)
                # Whatever is still covered now cannot be uncovered from there
                visited.add(square)
                continue
            failures[square] = failures.get(square, 0) + 1
            if failures[square] >= SQUARE_FAILURES:
                unreached.add(square)

    def tell_missions(self):
        self.read_progress()
        lines = []
        for place in self.places.values():
            if place.kind != MISSION or place.continent != self.continent or not self.is_in_campaign(place):
                continue
            left = len(place.squares & self.to_uncover)
            if left:
                lines.append(f"  {place.name} (map {place.id}), squares left: {left}")
        if lines:
            gw.info("Not uncovered around these missions, which you have to play yourself:")
            for line in lines:
                gw.info(line)

    def report(self):
        """The areas to which no way was found, and those that have failed."""
        self.tell_skipped()
        left = [place for place in self.places.values() if place.kind == AREA and self.needs(place.id)]
        if not left:
            gw.info("Every area is done, except for those that are skipped")
            return
        gw.warn(f"Areas that are left, but to which no way was found from the unlocked outposts: {len(left)}")
        for place in left:
            gw.info(f"  {place.name}")

    # Skipped maps

    def tell_skipped(self):
        skipped = [(what, id) for what in (VANQUISH, EXPLORE) for id in self.skipped.get(what, {})]
        if skipped:
            gw.info(f"Always skipped, by conf/notes/{SKIPPED}.json:")
        for what, id in skipped:
            gw.info(f"  {self.name(int(id))} ({what})")

    def note_failure(self, id, what, reason):
        """After enough of them, the map is left out for good."""
        name = self.name(id)
        # Another client may have changed it
        self.skipped = gw.notes.load(SKIPPED, {})
        failures = self.skipped.setdefault("failures", {})
        key = f"{what} {id}"
        count = failures.get(key, 0) + 1
        if count < MOST_FAILURES:
            failures[key] = count
            gw.warn(f"{name}: {what} has failed ({count} of {MOST_FAILURES}): {reason}. It will be tried again")
        else:
            # It is counted anew if the user takes the map out of the note
            failures.pop(key, None)
            self.skipped.setdefault(what, {})[str(id)] = f"{name}, {reason}, {time.strftime('%Y-%m-%d')}"
            gw.warn(
                f"{name}: {what} has failed {count} times: {reason}. It is always skipped from now on. "
                f"To try it again, remove it from conf/notes/{SKIPPED}.json"
            )
        gw.notes.save(SKIPPED, self.skipped)

    # Learning

    def learn_map(self, id):
        """Its exits, and what can be uncovered from it."""
        key = str(id)
        if id not in self.places:
            return
        try:
            if not self.exits.get(key):
                self.learn_exits(key)
            is_here = self.places[id].continent == self.continent
            if self.explore and is_here and key not in self.squares:
                squares = sorted(gw.world.squares_from_here())
                self.save_squares(key, {"squares": squares, "missed": []})
        except gw.Interrupted:
            raise
        except gw.Error as error:
            gw.warn(f"{self.name(id)} cannot be learned: {error}")

    def learn_exits(self, key):
        exits = []
        for at in gw.world.exits():
            x, y = gw.world.on_world_map(at) or (0, 0)
            exits.append([round(at.x), round(at.y), round(x), round(y), 0])
        if key not in self.exits or exits:
            self.save_exits(key, exits)
            gw.info(f"Exits of {self.name(int(key))}: {len(exits)}")

    def learn_exit(self, id, exit, to):
        exits = self.exits[str(id)]
        if exits[exit][4] != to:
            exits[exit][4] = to
            self.save_exits(str(id), exits)
            gw.info(f"Learned: {self.name(id)} leads to {self.name(to)}")

    def keep_missed(self, id):
        """What is still covered after a map was explored cannot be uncovered from it."""
        known = self.squares.get(str(id))
        left = self.squares_left(id)
        if known and left:
            missed = sorted(pairs(known["missed"]) | left)
            self.save_squares(str(id), {**known, "missed": missed})
            gw.info(
                f"Squares that could not be uncovered from {self.name(id)}: {len(left)}. They no longer count for it"
            )

    def save_exits(self, key, exits):
        self.exits[key] = exits
        save_one(ROUTES, key, exits)

    def save_squares(self, key, squares):
        self.squares[key] = squares
        save_one(SQUARES, key, squares)

    # What comes next

    def plan(self, current):
        """The next step to the cheapest thing to do. None if there is nothing.

        Searches from the current map and from every unlocked outpost through the known exits.
        """
        targets = {id for id in self.places if (id != current or self.must_travel) and self.needs(id)}
        if not targets:
            return None
        # The cheapest way to each map: cost, outpost to travel to, first exit
        ways = {}
        for id, place in self.places.items():
            if id == current and not self.must_travel:
                ways[id] = (0, None, None)
            elif self.can_travel_to(id):
                ways[id] = (TRAVEL_COST + SMALL_PARTY_COST * max(0, 8 - place.party), id, None)

        best, best_cost = None, math.inf
        done = set()
        queue = [(cost, id) for id, (cost, _, _) in ways.items()]
        heapq.heapify(queue)
        while queue:
            cost, id = heapq.heappop(queue)
            if id in done:
                continue
            # Everything after this costs more
            if cost >= best_cost:
                break
            done.add(id)
            _, travel, first = ways[id]
            if id in targets:
                best, best_cost = Step(travel, first, f"On the way to {self.name(id)}"), cost
                continue
            if str(id) not in self.exits:
                # Not seen yet, so its exits are not known
                if travel != id or not self.places[id].rectangle:
                    continue
                left, top, right, bottom = self.places[id].rectangle
                distance, target = self.nearest_target(targets, id, (left + right) / 2, (top + bottom) / 2)
                guess = cost + 2 * UNKNOWN_COST + distance / DISTANCE_COST
                if distance <= OUTPOST_REACH and guess < best_cost:
                    text = f"Looking for a way to {self.name(target)} from {self.name(id)}"
                    best, best_cost = Step(id, None, text), guess
                continue
            for number, (_, _, x, y, to) in enumerate(self.exits[str(id)]):
                if (id, number) in self.closed_exits:
                    continue
                exit = number if id == current and travel is None else first
                if to in self.places:
                    if to not in done and cost + 1 < ways.get(to, (math.inf,))[0]:
                        ways[to] = (cost + 1, travel, exit)
                        heapq.heappush(queue, (cost + 1, to))
                    continue
                # Not taken yet. Worth a try next to a map that is left
                if x == 0:
                    continue
                distance, target = self.nearest_target(targets, id, x, y)
                guess = cost + 1 + UNKNOWN_COST + distance / DISTANCE_COST
                if distance <= EXIT_REACH and guess < best_cost:
                    text = f"Trying an exit of {self.name(id)}, maybe to {self.name(target)}"
                    best, best_cost = Step(travel, exit, text), guess
        return best

    def nearest_target(self, targets, id, x, y):
        """Distance on the world map to the nearest area that is left on the same continent, and its ID."""
        # Exits are for areas. The bot travels to towns
        distances = [
            (self.places[target].distance_to(x, y), target)
            for target in targets
            if target != id
            and self.places[target].kind == AREA
            and self.places[target].continent == self.places[id].continent
        ]
        return min(distances, default=(math.inf, None))

    # Getting there

    def travel(self, id):
        """An outpost that does not work is not tried again in this run."""
        try:
            gw.travel.travel_to(self.version_today.get(id, id))
            return True
        except gw.Interrupted:
            return False
        except gw.Error as error:
            gw.warn(f"{error}")
            self.closed_outposts.add(id)
            return False

    def take_exit(self, id, exit):
        """Learns where it leads, and that the one behind it leads back. One that does not work is not tried again in this run."""
        x, y = self.exits[str(id)][exit][:2]
        try:
            gw.travel.find_exit((x, y))
        except gw.Interrupted:
            return
        except gw.Error as error:
            gw.warn(f"Could not leave {self.name(id)}: {error}")
            self.closed_exits.add((id, exit))
            return
        to = self.here()
        if to not in self.places:
            return
        self.has_tried = True
        self.learn_exit(id, exit, to)
        self.learn_map(to)
        me = gw.agents.player()
        back = [(me.distance_to((x, y)), number) for number, (x, y, *_) in enumerate(self.exits.get(str(to), []))]
        distance, number = min(back, default=(math.inf, None))
        if distance < BACK_REACH and self.exits[str(to)][number][4] == 0:
            self.learn_exit(to, number, id)


def save_one(note, key, value):
    """Changes one map in a note. Another client may have learned something about others meanwhile."""
    all = gw.notes.load(note, {})
    all[key] = value
    gw.notes.save(note, all)


def pairs(squares):
    return {(column, row) for column, row in squares}


def check(ended):
    if ended != gw.Ended.DONE:
        reasons = {
            gw.Ended.TIME_LIMIT: "it took too long",
            gw.Ended.MAP_CHANGED: "the player has left the map",
            gw.Ended.PARTY_WIPED: "the party was wiped",
        }
        raise gw.Error(reasons[ended])


def square_of(at):
    """The square of the world map in which somebody stands. None if the map has no place there."""
    place = gw.world.on_world_map(at)
    if place is None:
        return None
    x, y = place
    # A point on the edge belongs to the square on its right and above it
    return math.floor((x + 1 / 64) / SQUARE_SIZE), math.ceil((y - 1 / 64) / SQUARE_SIZE) - 1


def wait_until_uncovered(square):
    """Up to 3 seconds."""
    column, row = square
    around = {(column + x, row + y) for x in (-1, 0, 1) for y in (-1, 0, 1)}
    for _ in range(6):
        gw.sleep(0.5)
        if not around & gw.world.to_uncover():
            return
