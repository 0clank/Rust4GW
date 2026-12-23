"""Goes to a boss of the chosen profession in hard mode, kills him, and picks up his elite tome.

Ported from src/farms/EliteTomes.au3 of BotsHub, Apache License 2.0. It says that the bosses, outposts and rough routes come
from the Elite Tome Farmer of XLeek (Py4GW Reforged). Changed: written in Python for Rust4GW. The places where bosses were killed
are written to the log, but not remembered for the next run.
"""

from typing import NamedTuple

import gw


class Farm(NamedTuple):
    boss: str
    area: str
    # Near the exit of the outpost
    exit: tuple
    route: list


# The outposts are in the JSON file. The original has no route for the Ritualist and the Paragon either
FARMS = {
    "Warrior": Farm(
        "Geoffer Pain Bringer",
        "BOREAS_SEABED_EXPLORABLE",
        (3528, 7393),
        [(13348, -8770), (10377, -9455), (9255, -8512)],
    ),
    "Ranger": Farm(
        "Milodestus the Wrangler",
        "BOREAS_SEABED_EXPLORABLE",
        (3528, 7393),
        [(13348, -8770), (14135, -7148), (19533, -9350), (21159, -6510)],
    ),
    "Monk": Farm("Byzzr Wingmender", "MELANDRUS_HOPE", (-7622, 1811), [(-10570, 9687)]),
    "Necromancer": Farm(
        "Terob Roundback",
        "THE_FLOODPLAIN_OF_MAHNKELON",
        (-15418, 8852),
        [(-15215, 7701), (-18430, 3372)],
    ),
    "Mesmer": Farm(
        "Kemil the Inept",
        "ALCAZIA_TANGLE",
        (19430, -10784),
        [(11594, -7013), (7911, -9104), (4916, -10775), (3654, -12346), (1732, -10734)],
    ),
    "Elementalist": Farm(
        "Hajok Earthguardian",
        "YATENDI_CANYONS",
        (-6277, -1723),
        [(1229, -5505), (-3647, -7161), (-7123, -9547), (-8897, -10774)],
    ),
    "Assassin": Farm(
        "Ssaresh",
        "MAISHANG_HILLS",
        (-16459, 13664),
        [(-20784, 8636), (-21481, 5989), (-19301, 3070)],
    ),
    "Ritualist": Farm("Ritualist's Construct", "MOROSTAV_TRAIL", (-13852, -7808), []),
    "Paragon": Farm("Jishol Darksong", "RESPLENDENT_MAKUUN", (-18684, 13496), []),
    "Dervish": Farm(
        "Dabineh Deathbringer",
        "SUNWARD_MARCHES",
        (22979, 14102),
        [(20771, 11922), (16658, 6768), (18271, 5551), (18543, -11)],
    ),
}

# Ground this close was seen: a boss there would be on the compass
COVER = 3500
# Someone who was this close and is gone for a while was killed: minions can use up his body
GONE_RANGE = 2500
GONE_AFTER = 3
# Not to look at everyone too often
LOOK_EVERY = 0.4
# Failed ways to a boss before he is given up
MOST_FAILURES = 8

STEPS = 4


def run(gw):
    profession = gw.variant() or "Warrior"
    farm = FARMS[profession]
    tome = f"{profession.upper()}_ELITETOME"
    if not gw.party.heroes():
        gw.warn("There are no heroes in the party")

    gw.step(1, STEPS, "Leaving the outpost")
    gw.travel.find_exit(farm.exit, farm.area)

    gw.step(2, STEPS, f"Looking for {farm.boss}")
    tomes = gw.items.count_carried(tome)
    boss = Boss(profession.lower())
    hunt(boss, farm.route)

    gw.step(4, STEPS, "Picking up the tome")
    # It takes a moment to drop
    gw.sleep_about(1.5)
    gw.items.pick_up_items(GONE_RANGE, also=[tome])
    found = gw.items.count_carried(tome) - tomes
    x, y = boss.at
    gw.info(f"The boss died at {x:.0f}, {y:.0f}: {'an elite tome!' if found > 0 else 'no elite tome this time'}")


def hunt(boss, route):
    """Until he is dead. A search that has found him goes on where it was if it was for nothing."""
    while not boss.is_dead:
        if boss.id is not None:
            go_to_boss(boss)
            continue
        check(gw.fight.sweep(first=route, hunt=False, cover=COVER, until=boss.is_found))
        if not boss.is_found():
            raise gw.Error("the whole map was searched, but there is no boss of this profession")
        if not boss.is_dead:
            gw.step(3, STEPS, "Killing the boss")


def go_to_boss(boss):
    """Goes where he was seen last, and fights on the way until he is dead."""
    for _ in range(MOST_FAILURES):
        try:
            check(gw.move.go_to(boss.at, failures=MOST_FAILURES, until=boss.has_died))
        except (gw.PartyWiped, gw.Interrupted, LeftArea):
            raise
        except gw.Error as error:
            gw.info(f"{error}")
            break
        gw.sleep(0.5)
        boss.look()
        if boss.is_dead:
            return
        if not boss.is_in_sight:
            # Perhaps dead. That is known a moment later
            if boss.was_near:
                gw.sleep(GONE_AFTER)
                boss.look()
            if not boss.is_dead:
                gw.info("The boss is no longer there, looking for him")
                boss.id = None
            return
    gw.warn("Could not kill the boss, looking for another one")
    boss.give_up()


class LeftArea(gw.Error):
    """The player is on another map."""


def check(ended):
    if ended == gw.Ended.MAP_CHANGED:
        raise LeftArea("the player has left the area before the boss was killed")


class Boss:
    """The one that the player goes for, whoever has the profession."""

    def __init__(self, profession):
        self.profession = profession
        self.id = None
        # Where he was seen last, and when
        self.at = None
        self.seen_at = 0
        self.looked_at = 0
        self.is_in_sight = False
        # The player was close to him then, so he cannot have walked away unseen
        self.was_near = False
        self.is_dead = False
        # All bosses met, by ID: whether they are of the profession. A body may no longer look like a boss
        self.met = {}
        self.given_up = set()

    # What walks and fights ask

    def is_found(self):
        self.look_sometimes()
        return self.is_dead or self.id is not None

    def has_died(self):
        self.look_sometimes()
        return self.is_dead

    def look_sometimes(self):
        if gw.now() - self.looked_at > LOOK_EVERY:
            self.look()

    def look(self):
        self.looked_at = gw.now()
        if self.is_dead:
            return
        bosses = [agent for agent in gw.agents.all() if agent.kind == "living" and self.is_wanted(agent)]
        body = next((boss for boss in bosses if boss.is_dead), None)
        if body is not None:
            self.note(body)
            self.is_dead = True
            return
        # The ID of one that is gone can belong to a friend now
        foes = [boss for boss in bosses if boss.allegiance == "foe"]
        if self.id is None:
            foe = next((foe for foe in foes if foe.id not in self.given_up), None)
        else:
            foe = next((foe for foe in foes if foe.id == self.id), None)
        self.is_in_sight = foe is not None
        if foe is not None:
            self.note(foe)
        elif self.id is not None and self.was_near and gw.now() - self.seen_at >= GONE_AFTER:
            me = gw.agents.player()
            if not me.is_dead and me.distance_to(self.at) < GONE_RANGE:
                gw.info("The boss is gone, so he must be dead")
                self.is_dead = True

    def note(self, boss):
        self.id = boss.id
        self.at = boss.position
        self.seen_at = gw.now()
        self.was_near = gw.agents.player().distance_to(boss) < GONE_RANGE

    def is_wanted(self, agent):
        if agent.id in self.met:
            return self.met[agent.id]
        if agent.allegiance != "foe" or not agent.is_boss:
            return False
        # Better to go for one too many than to walk past the right one
        wanted = agent.profession in (self.profession, None)
        x, y = agent.position
        kind = agent.profession or "unknown profession"
        gw.info(f"Boss seen at {x:.0f}, {y:.0f}: model {agent.model}, {kind}{', going for him' if wanted else ''}")
        self.met[agent.id] = wanted
        return wanted

    def give_up(self):
        self.given_up.add(self.id)
        self.id = None
