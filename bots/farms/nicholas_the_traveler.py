"""Farms what Nicholas the Traveler wants this week, brings it to him, and comes back with the gifts.

https://wiki.guildwars.com/wiki/Nicholas_the_Traveler. What he wants and where he is comes from nicholas_weeks.py, and the best farm
from nicholas_farms.py, which reads world/world.db.

Two notes in conf/notes:

- nicholas_gifts: how many gifts came in which week, so that the bot does not farm for nothing. He gives five for each account, and
  the game does not tell the bot which account plays: that is what the variant is for.
- nicholas_farms: for each item and map the seconds and pieces of all trips so far.
"""

import math
import re
import time
from pathlib import Path

import gw
import nicholas_farms
import nicholas_weeks as weeks
from nicholas_farms import Way

DATABASE = Path(__file__).resolve().parents[2] / "world" / "world.db"

GIFT = "GIFT_OF_THE_TRAVELLER"
GIFTS = "nicholas_gifts"
FARMS = "nicholas_farms"
ANOTHER_ACCOUNT = "Another account"

# From The Catacombs to Ascalon Academy, from Green Hills County to Fort Ranik, and Piken Square
PRE_SEARING = [*range(145, 152), *range(160, 167), 779]
# The list of the program knows no exit that leads to these. Where one comes from is on their pages in the wiki, under "Exits" or
# "Getting there"
BEHIND = {
    17: 18,  # Talmark Wilderness, from The Black Curtain
    233: 226,  # Raisu Palace, from Imperial Sanctum
    247: 273,  # Boreas Seabed, from Zos Shivros Channel
    256: 284,  # Sunjiang District, from Zin Ku Corridor
    269: 284,  # Tahnnakai Temple, from Zin Ku Corridor
    413: 434,  # The Hidden City of Ahdashim, from Dasha Vestibule
    443: 442,  # Poisoned Outcrops, from Lair of the Forgotten
    625: 652,  # Battledepths, from Central Transfer Chamber
}

# The party has to leave so long before he moves on. "If you enter an explorable area before he moves and reach him afterwards, he
# will not talk to you"
LATE = 30 * 60
FREE_SLOTS = 5
# Failed trips to a map before it is left out in this run, and tries to get to him
MOST_FAILURES = 2
# One that drops the item is gone to from here, if it is not where it was recorded
SIGHT = 4000
# So near to where a group was recorded counts as there
NEAR = 300
# Ground this close counts as seen in the search for him: the compass shows him from 5000
SEARCH = 3000
# Pages of his dialog, and how often he is spoken to
MOST_PAGES = 5
MOST_TALKS = 8


def run(gw, clock=time.time, database=DATABASE):
    gw.map.wait_loaded()
    if gw.map.id() in PRE_SEARING:
        raise gw.Refused("Nicholas the Traveler is not in pre-Searing Ascalon")
    if not Path(database).exists():
        raise gw.Refused("world/world.db is missing, which comes with the program: without it the bot knows no farms")
    with nicholas_farms.Database(database) as world:
        Errand(world, clock, gw.variant() == ANOTHER_ACCOUNT).run()


class Ways:
    """Ways on foot from the outposts of the character."""

    def __init__(self, world):
        unlocked = gw.world.unlocked()
        self.outposts = {
            outpost.id: outpost.name
            for outpost in gw.world.outposts()
            if outpost.id not in PRE_SEARING and unlocked & {outpost.id, outpost.id_today}
        }
        areas = {area.id: area.name for area in gw.world.areas() if area.kind == "explorable" and area.name}
        self.areas = {map: name for map, name in world.maps(areas).items() if map not in PRE_SEARING}
        self.found = {}

    def name(self, map):
        return self.areas.get(map) or self.outposts.get(map) or f"map {map}"

    def to(self, map):
        """The shortest one to an area. None if there is none."""
        if map not in self.found:
            self.found[map] = self.look_for(map) if map in self.areas else None
        return self.found[map]

    def look_for(self, map):
        before = BEHIND.get(map)
        if before in self.outposts:
            return Way(before, 1, 0, None, party_of(before))
        if before is not None:
            way = self.to(before)
            return way and way._replace(maps=way.maps + 1, arrive=None)
        ways = [way for way in (self.between(outpost, map) for outpost in self.outposts) if way]
        return min(ways, key=lambda way: (way.seconds, way.outpost), default=None)

    def between(self, outpost, map):
        exits = gw.world.way(outpost, map)
        if not exits:
            return None
        here, distance = None, 0
        for _, exit, _, arrive in exits:
            distance += here.distance_to(exit) if here else 0
            here = arrive
        return Way(outpost, len(exits), distance, tuple(here), party_of(outpost))

    def walk(self, map):
        """From the outpost of `to` into the map."""
        before = BEHIND.get(map)
        if before is None:
            gw.travel.walk_to(map)
            return
        outpost = gw.map.id()
        tried = set()
        while True:
            if before not in self.outposts:
                self.walk(before)
            exits = [exit for exit in gw.world.exits() if tuple(exit) not in tried]
            if not exits:
                raise gw.Error(f"no exit of {self.name(before)} leads to {self.name(map)}")
            tried.add(tuple(exits[0]))
            if gw.travel.find_exit(exits[0]) == map:
                return
            gw.travel.travel_to(outpost)


def party_of(outpost):
    """The largest party with which one can leave it."""
    return min(gw.world.area(outpost).party_limit or 8, 8)


class Errand:
    def __init__(self, world, clock, is_another_account):
        self.world = world
        self.clock = clock
        self.is_another_account = is_another_account
        self.ways = Ways(world)
        self.measured = gw.notes.load(FARMS, {})
        self.failures = {}
        # The town in which bags, mode and party are right
        self.ready_in = None
        self.number = weeks.number_at(clock())
        # Gifts of this week that the account has, as far as that is known
        self.gifts = 0

    def run(self):
        self.begin_week()
        while self.gifts < weeks.MOST_GIFTS:
            if self.is_late() and not self.can_still_bring():
                self.number += 1
                gw.info("There is not enough time left for this week, so the bot goes on with the next one")
                self.begin_week()
            elif self.carried() >= self.wanted() or self.is_late():
                self.bring()
            elif not self.farm(self.week.item, self.week.model, self.wanted()):
                self.do_without_farm()
        gw.info(f"The {weeks.MOST_GIFTS} gifts of this week are done. {self.next_week()}")

    # The week

    @property
    def week(self):
        return weeks.WEEKS[self.number % len(weeks.WEEKS)]

    def begin_week(self):
        note = {} if self.is_another_account else gw.notes.load(GIFTS, {})
        self.gifts = note.get("gifts", 0) if note.get("week") == self.number else 0
        if self.gifts >= weeks.MOST_GIFTS:
            raise gw.Refused(
                f"the {weeks.MOST_GIFTS} gifts of this week were collected on this computer already. {self.next_week()}. "
                f'For another account, choose the variant "{ANOTHER_ACCOUNT}"'
            )
        week = self.week
        gw.info(
            f"Nicholas the Traveler is in {week.map_name} and wants {week.amount} {week.item} for a gift. "
            f"Gifts left: {weeks.MOST_GIFTS - self.gifts}. {self.next_week()}"
        )
        if self.ways.to(week.map) is None:
            raise gw.Refused(
                f"this character has no outpost from which a way to {week.map_name} is known, where Nicholas is this week"
            )
        if not gw.map.is_outpost():
            # The storage chest is only there
            self.get_ready(self.ways.to(week.map).outpost)
        self.take_out(week.model, self.wanted())

    def next_week(self):
        next = weeks.FROM + (self.number + 1) * weeks.WEEK
        following = weeks.WEEKS[(self.number + 1) % len(weeks.WEEKS)]
        when = time.strftime("%Y-%m-%d, %H:%M", time.localtime(next))
        return f"From {when} he wants {following.amount} {following.item}"

    def seconds_left(self):
        return weeks.FROM + (self.number + 1) * weeks.WEEK - self.clock()

    def is_late(self):
        return self.seconds_left() < LATE

    def can_still_bring(self):
        return self.seconds_left() > 0 and self.carried() >= self.week.amount

    def wanted(self):
        return self.week.amount * (weeks.MOST_GIFTS - self.gifts)

    def carried(self):
        return gw.items.count_carried(self.week.model)

    def take_out(self, item, amount):
        if gw.items.count_carried(item) < amount:
            gw.items.take_from_storage(item, amount)

    # Farming

    def get_ready(self, outpost):
        """In this outpost, with a party and room in the bags."""
        for _ in range(2):
            gw.travel.travel_to(outpost)
            town = gw.map.id()
            if self.ready_in == town and gw.items.free_slots() >= FREE_SLOTS:
                return
            # That can lead to another town
            gw.travel.prepare_town(hard_mode=False, free_slots=FREE_SLOTS)
            if gw.map.id() == town:
                self.ready_in = town
                return
        raise gw.Error(f"the party did not get ready in {self.ways.name(outpost)}")

    def farms(self, name, needed):
        measured = {int(map): trips for map, trips in self.measured.get(name, {}).items()}
        finder = nicholas_farms.Finder(self.world, self.ways.areas, self.ways.to, measured)
        farms = finder.farms(name, needed, weeks.KNOWN.get(name, ()))
        return [farm for farm in farms if self.failures.get(farm.map, 0) < MOST_FAILURES]

    def farm(self, name, model, wanted):
        """One trip to the best farm for an item, of which there should be `wanted` pieces. False if there is none."""
        carried = gw.items.count_carried(model)
        farm = next(iter(self.farms(name, wanted - carried)), None)
        if farm is None:
            return False
        area, outpost = self.ways.name(farm.map), self.ways.name(farm.outpost)
        gw.step(carried + 1, wanted + 1, f"{name} in {area}")
        gw.info(
            f"Going from {outpost} to {area}, where {farm.droppers:.0f} foes should drop {name}: {carried} of {wanted} so far, and "
            f"about {farm.seconds_needed / 3600:.1f} hours to go"
        )
        began = gw.now()
        try:
            self.get_ready(farm.outpost)
            self.ways.walk(farm.map)
            self.harvest(farm, model, wanted)
        except gw.Error as error:
            # The connection may be lost
            gw.map.wait_loaded()
            self.failures[farm.map] = self.failures.get(farm.map, 0) + 1
            gw.warn(f"The trip to {area} has failed: {error}")
        self.measure(name, farm.map, gw.now() - began, gw.items.count_carried(model) - carried)
        return True

    def harvest(self, farm, model, wanted):
        def is_over():
            return gw.items.count_carried(model) >= wanted or self.is_late()

        if not farm.places:
            check(gw.fight.sweep(also=[model], until=is_over))
            return
        left = list(farm.places)
        while left and not is_over():
            here = gw.agents.player()
            place = min(left, key=here.distance_to)
            left.remove(place)
            check(gw.move.go_to(place, until=is_over))
            self.hunt(model, farm.models, is_over)
            gw.items.pick_up_items(also=[model])

    def hunt(self, item, models, is_over):
        """Goes to those in sight that drop the item, as some walk around."""
        gone_to = set()
        while not is_over():
            foes = [foe for foe in gw.agents.foes(SIGHT) if foe.model in models and foe.id not in gone_to]
            if not foes:
                return
            gone_to.add(foes[0].id)
            try:
                check(gw.move.go_to(foes[0], until=is_over))
                check(gw.fight.kill_foes(also=[item], until=is_over))
            except gw.PartyWiped:
                raise
            except gw.Error as error:
                # Such as behind a wall
                gw.info(f"Could not get to a foe: {error}")

    def measure(self, name, map, seconds, pieces):
        # Another client may have saved others meanwhile
        self.measured = gw.notes.load(FARMS, {})
        trips = self.measured.setdefault(name, {})
        took, got = trips.get(str(map), (0, 0))
        trips[str(map)] = [took + round(seconds), got + max(pieces, 0)]
        gw.notes.save(FARMS, self.measured)
        gw.info(f"{pieces} {name} in {seconds / 60:.0f} minutes")

    # What no foe drops

    def do_without_farm(self):
        """Brings what there is, farms what a collector wants for it, or says what the player has to do."""
        if self.carried() >= self.week.amount:
            self.bring()
            return
        item, missing = self.week.item, self.wanted() - self.carried()
        for trade in self.world.trades(item, "collector"):
            if len(trade.costs) != 1:
                continue
            [(name, each)] = trade.costs
            model = self.world.model(name)
            if model is None:
                continue
            amount = each * missing
            self.take_out_in_town(model, amount)
            while gw.items.count_carried(model) < amount:
                if not self.farm(name, model, amount):
                    break
            else:
                raise gw.Refused(
                    f"the character has {amount} {name} now. Trade them for {missing} {item} with {trade.npc} in {' or '.join(trade.places)}, and "
                    "start the bot again"
                )
        raise gw.Refused(f"{missing} {item} are missing, and the bot knows no farm for it. {self.who_has(item)}")

    def take_out_in_town(self, model, amount):
        if gw.map.is_outpost():
            self.take_out(model, amount)

    def who_has(self, item):
        open = {nicholas_farms.key(name) for name in self.ways.outposts.values()}

        def order(trade):
            """First those to whom the character can travel, and then the cheapest."""
            is_open = any(nicholas_farms.key(place) in open for place in trade.places)
            return not is_open, trade.gold or math.inf

        for kind, does in (("sells", "sells it"), ("collector", "gives it"), ("crafts", "makes it")):
            trades = sorted(self.world.trades(item, kind), key=order)
            if trades:
                best = trades[0]
                costs = [f"{amount} {name}" for name, amount in best.costs] + [f"{best.gold} gold"] * bool(best.gold)
                return f"{best.npc} in {' or '.join(best.places)} {does} for {' and '.join(costs)}. {BRING}"
        return f"The database does not say who has it. {BRING}"

    # Nicholas

    def bring(self):
        """Gets to him and trades. Raises Refused if that does not work."""
        week = self.week
        if self.seconds_left() > weeks.WEEK:
            self.wait_for_week()
        for _ in range(MOST_FAILURES):
            gw.step(self.wanted() + 1, self.wanted() + 1, f"Nicholas the Traveler in {week.map_name}")
            try:
                if gw.map.id() != week.map or gw.map.is_outpost():
                    self.get_ready(self.ways.to(week.map).outpost)
                    self.ways.walk(week.map)
                nicholas = self.find()
                if nicholas is None:
                    gw.warn(f"Nicholas the Traveler was not found in {week.map_name}")
                elif self.trade(nicholas):
                    gw.travel.travel_to(self.ways.to(week.map).outpost)
                    return
            except gw.Error as error:
                gw.map.wait_loaded()
                gw.warn(f"The way to Nicholas the Traveler has failed: {error}")
            if self.seconds_left() < 0:
                # He is somewhere else now and wants something else
                return
            # He is not always there: https://wiki.guildwars.com/wiki/Nicholas_the_Traveler. Another instance can help
            gw.travel.travel_to(self.ways.to(week.map).outpost)
        raise gw.Refused(
            f"the bot did not get a gift from Nicholas the Traveler in {week.map_name}, and the log says why. The character has "
            f"{self.carried()} {week.item}"
        )

    def wait_for_week(self):
        gw.info("Waiting until Nicholas the Traveler gets there")
        while self.seconds_left() > weeks.WEEK:
            gw.sleep(10)

    def find(self):
        """Goes to him. None if he is not there."""
        gw.npc.watch_dialogs()
        others = set()
        found = []

        def sees_him():
            for agent in gw.agents.all():
                if agent.allegiance != "npc" or agent.id in others or agent.is_spirit:
                    continue
                name = gw.npc.name(agent)
                if name is not None and is_nicholas(name):
                    found[:] = [agent]
                    return True
                if name is not None:
                    others.add(agent.id)
            return False

        place = weeks.PLACES.get(self.week.map)
        if place is not None:
            check(gw.move.go_to(place, until=sees_him))
            # The names come a moment later
            gw.sleep(1)
            sees_him()
        if not found:
            check(gw.fight.sweep(hunt=False, cover=SEARCH, until=sees_him))
        if not found:
            return None
        check(gw.move.go_to(found[0], until=lambda: gw.agents.player().distance_to(found[0]) < NEAR))
        return found[0]

    def trade(self, nicholas):
        """True if he gave anything."""
        before = self.gifts
        for talk in range(MOST_TALKS):
            if self.gifts >= weeks.MOST_GIFTS or self.carried() < self.week.amount:
                break
            got = self.talk(nicholas, talk)
            if got:
                self.gifts += got
                gw.info(f"Nicholas the Traveler gave {got} gifts")
                self.note_gifts()
            elif self.gifts > before:
                # The account had some of this week before
                gw.info("He gives no more this week")
                self.gifts = weeks.MOST_GIFTS
                self.note_gifts()
            elif talk:
                gw.warn(
                    f"Nicholas the Traveler gave nothing for {self.carried()} {self.week.item}. He gives {weeks.MOST_GIFTS} gifts for "
                    "each account and week, so they were probably collected before"
                )
                break
        return self.gifts > before

    def talk(self, nicholas, turn):
        """Says yes to everything, and gives the number of gifts that came."""
        before = gw.items.count_carried(GIFT)
        gw.npc.open(nicholas)
        for _ in range(MOST_PAGES):
            page = gw.npc.dialog()
            if page is None or not page[2]:
                break
            gw.npc.answer([best_offer(page[2], turn)])
        try:
            gw.wait_until("the gifts", 3, lambda: gw.items.count_carried(GIFT) > before)
        except gw.Timeout:
            return 0
        return gw.items.count_carried(GIFT) - before

    def note_gifts(self):
        if not self.is_another_account:
            gw.notes.save(GIFTS, {"week": self.number, "gifts": self.gifts})


BRING = "Put it into the bags or the storage chest, and start the bot again"


def is_nicholas(name):
    return name.lower().startswith("nichol")


def best_offer(offers, turn):
    """The number of the answer that gets the most. He asks first "I have some right here!" or "Let me get back to you on that!", and
    then, with enough for several gifts, "You can have 5 of them!" or "How about just 1 of them?". If the first answer was wrong, the
    second time it is the other one."""
    numbers = {id: [int(number) for number in re.findall(r"\d+", text or "")] for id, text in offers}
    if any(numbers.values()):
        return max(numbers, key=lambda id: max(numbers[id], default=0))
    return offers[turn % len(offers)][0]


def check(ended):
    if ended != gw.Ended.DONE:
        raise gw.Error(f"the walk ended early: {ended}")
