"""Runs through Ice Cliff Chasms, past all foes, and opens the chests on the way.

Ported from src/runs/Boreal.au3 of BotsHub, by JackLinesMatthews, with Kronos and Gahais, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import ADJACENT, COMPASS, SPELLCAST
from support import ChestWalk, Support

WAY_OUT = [(5600, -27900), (5200, -27900), (3986, -27642)]
WAY_BACK = [(5232, -27891)]

# The skills of the builds in the JSON file. The first two are Deadly Paradox and Shadow Form for all but dervishes, and stay
# unused
PIOUS_RENEWAL = 1
PIOUS_HASTE = 2
SHROUD_OF_DISTRESS = 3
DWARVEN_STABILITY = 4
I_AM_UNSTOPPABLE = 5
DASH = 6
DEATHS_CHARGE = 7
HEART_OF_SHADOW = 8

WEAPON_SET = 3
# Places in the list of heroes: Melonni and Kahmu, and General Morgahn
HEALERS = [2, 1]
CURERS = [3]

MOUNTAIN_PINESOUL = 6539
MOUNTAIN_ALOE = 6540

WAY = [(2728, -25294), (2900, -22272), (-1000, -19801), (-2570, -17208)]
# From here the others can be seen
MIDDLE = (-4218, -15219)
POINT_LIMIT = 120
POINT_TRIES = 2


def run(gw):
    # The original looks a moment later, on the way out
    if gw.items.count_carried("LOCKPICK") == 0:
        raise gw.Refused("there are no lockpicks to open chests")
    gw.travel.leave_outpost(WAY_OUT, "ICE_CLIFF_CHASMS", WAY_BACK)
    Runner().run()


class Runner:
    def __init__(self):
        self.support = Support(HEALERS, CURERS)
        self.support.stay_here()
        self.is_dervish = gw.agents.player().profession == "dervish"
        self.opened = 0

    def run(self):
        steps = len(WAY) + 2
        for number, point in enumerate(WAY, start=1):
            gw.step(number, steps, f"Spot 1, point {number}")
            self.run_to(point)
        self.open_chests()

        gw.step(steps - 1, steps, "Spot 2")
        self.run_to(MIDDLE)
        closed = len(gw.items.chests(COMPASS))
        wanted = self.opened + closed
        gw.info(f"{closed} more chests here")
        gw.step(steps, steps, "Chests around spot 2")
        for _ in range(closed):
            self.open_chests()
            if self.opened >= wanted:
                break
            self.run_to(MIDDLE)
        gw.info(f"Opened {self.opened} chests")

    def open_chests(self):
        self.opened += gw.items.open_chests(COMPASS, ChestWalk(self.speed_up, self.get_free))
        gw.agents.check_alive()

    def run_to(self, point):
        for _ in range(POINT_TRIES):
            # The original does this before each step
            gw.party.change_weapon_set(WEAPON_SET)
            until = gw.now() + POINT_LIMIT
            while gw.now() < until:
                if gw.agents.player().distance_to(point) <= ADJACENT:
                    return
                gw.move.start(point)
                self.speed_up()
                gw.sleep(0.25)
                gw.agents.check_alive()
            gw.warn(f"Did not get to {point} in {POINT_LIMIT} seconds")
        raise gw.Error(f"the player did not get to {point}")

    def speed_up(self):
        self.support.cast()
        health = gw.agents.player().health
        if health < 0.2 and can_use(HEART_OF_SHADOW, 5):
            gw.skills.use_skill(HEART_OF_SHADOW, nearest_foe())
        if health < 0.6 and can_use(SHROUD_OF_DISTRESS, 10):
            gw.skills.use_skill(SHROUD_OF_DISTRESS)
        if can_use(I_AM_UNSTOPPABLE, 5) and (gw.skills.has_effect("CRIPPLED") or is_plant_near()):
            gw.skills.use_skill(I_AM_UNSTOPPABLE)
        if can_use(DWARVEN_STABILITY, 5):
            gw.skills.use_skill(DWARVEN_STABILITY)
            gw.sleep(0.1)
        if self.is_dervish:
            if can_use(PIOUS_HASTE, 10):
                gw.skills.use_skill(PIOUS_RENEWAL)
                gw.sleep(0.1)
                gw.skills.use_skill(PIOUS_HASTE)
        elif can_use(DASH, 5):
            gw.skills.use_skill(DASH)

    def get_free(self):
        if can_use(HEART_OF_SHADOW, 5):
            gw.skills.use_skill(HEART_OF_SHADOW, nearest_foe())
        elif can_use(DEATHS_CHARGE, 5):
            foes = gw.agents.foes(SPELLCAST)
            if foes:
                gw.skills.use_skill(DEATHS_CHARGE, foes[-1])


def can_use(skill, energy):
    return gw.agents.player().energy >= energy and gw.skills.is_recharged(skill)


def nearest_foe():
    """None for the player, if there is no foe."""
    return next(iter(gw.agents.foes()), None)


def is_plant_near():
    return any(foe.model in (MOUNTAIN_PINESOUL, MOUNTAIN_ALOE) for foe in gw.agents.foes(SPELLCAST))
