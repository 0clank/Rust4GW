"""Runs to one place on Barbarous Shore where a chest can be, and opens it.

Ported from src/runs/BarbarousShore.au3 of BotsHub, by caustic-kronos, with Gahais and GitHub Copilot, Copyright 2025
caustic-kronos, Apache License 2.0. Changed: written in Python for Rust4GW, without the log for finding mistakes. It
does not walk on while it casts Shadow Form on the way to a chest, or a skill to get free.
"""

import math

import gw
from gw import COMPASS, SPELLCAST
from support import ChestWalk, Support, can_use, check_lockpicks, foe_behind, leave_outpost

# The last point is the exit
WAY_OUT = [(-17236, 17474), (-15948, 18021), (-14576, 18262), (-14012, 18242)]
WAY_BACK = [(-14062, 18220), (-14500, 18540)]

# The skills of the build in the JSON file
DEADLY_PARADOX = 1
SHADOW_FORM = 2
DWARVEN_STABILITY = 3
DARK_ESCAPE = 4
I_AM_UNSTOPPABLE = 5
DASH = 6
DEATHS_CHARGE = 7
HEART_OF_SHADOW = 8

# The last point is where the chest can be
WAY = [
    (-12830, 17372), (-12562, 17138), (-12279, 16879), (-11902, 16271), (-11860, 15544), (-11870, 14824),
    (-12061, 14121), (-12270, 13426), (-12483, 12728), (-12834, 12096), (-13177, 11454), (-13491, 10801),
    (-13761, 10122), (-13993, 9331), (-14132, 8709), (-14220, 8316), (-14408, 7760), (-14754, 7308),
    (-15098, 6689), (-15237, 6333),
]
WAY_LIMIT = 5 * 60
POINT_LIMIT = 45

CHEST_RANGE = COMPASS + 300
PICK_UP_TRIES = 3

# How often the player stands still before it gets free
BLOCKED = 3
SIDE_STEP = 520

SHADOW_FORM_AGAIN = 0.8
# A stance ends Deadly Paradox, which has to last until Shadow Form is cast
NO_STANCE = 2.5
CAST_LIMIT = 3


def run(gw):
    begin()
    Runner().run()


def begin():
    check_lockpicks()
    leave_outpost(WAY_OUT, "BARBAROUS_SHORE", WAY_BACK)


class Runner:
    def __init__(self):
        self.support = Support()
        self.support.stay_here()
        # When both skills for Shadow Form were used last, and Deadly Paradox
        self.shadow_form_at = -math.inf
        self.paradox_at = -math.inf

    def run(self):
        gw.step(1, 2, "Running to the chest")
        until = gw.now() + WAY_LIMIT
        for point in WAY:
            if gw.now() > until or not self.run_to(point):
                raise gw.Error("did not get to the place of the chest")
        gw.step(2, 2, "Opening the chest")
        if self.open_chests() == 0:
            gw.info("There was no chest this time")

    def run_to(self, point):
        """False if something is in the way for too long."""
        until = gw.now() + POINT_LIMIT
        blocked = 0
        gw.move.start(point)
        while gw.agents.player().distance_to(point) > 100:
            if gw.now() > until:
                gw.warn(f"Did not get to {point} in {POINT_LIMIT} seconds")
                return False
            self.keep_up()
            self.support.cast()

            me = gw.agents.player()
            if not me.is_casting:
                if me.is_moving:
                    blocked = 0
                else:
                    blocked += 1
                    gw.move.start(point)
            if blocked >= BLOCKED:
                blocked = 0
                get_past(point)
            gw.sleep_about(0.25)
            gw.agents.check_alive()
        return True

    def open_chests(self):
        opened = gw.items.open_chests(CHEST_RANGE, ChestWalk(self.survive, go_to_loot))
        gw.agents.check_alive()
        if opened > 0:
            for _ in range(PICK_UP_TRIES):
                # Something can stand in the way for a moment. Without anything to pick up, this does nothing
                gw.items.pick_up_items(COMPASS, ChestWalk(self.survive, go_to_loot))
                gw.agents.check_alive()
        return opened

    def survive(self):
        """On the way to chests and items."""
        self.support.cast()
        self.keep_up()
        # The next step would end the casting
        until = gw.now() + CAST_LIMIT
        while gw.agents.player().is_casting and gw.now() < until:
            gw.sleep(0.05)

    def keep_up(self):
        """Shadow Form all the time, and under it a stance that makes faster."""
        self.use_shadow_form()
        if not gw.skills.has_effect("SHADOW_FORM"):
            return
        if gw.agents.player().is_casting or gw.now() - self.paradox_at < NO_STANCE:
            return

        if not gw.skills.has_effect("DWARVEN_STABILITY") and can_use(DWARVEN_STABILITY, 5):
            gw.skills.start_skill(DWARVEN_STABILITY)
            # It has to be there before the stance that it makes longer
            until = gw.now() + 0.8
            while not gw.skills.has_effect("DWARVEN_STABILITY") and gw.now() < until:
                gw.sleep(0.02)

        is_escaping = gw.skills.has_effect("DARK_ESCAPE")
        if gw.skills.is_recharged(DARK_ESCAPE):
            if not is_escaping and gw.agents.player().energy >= 5:
                gw.skills.start_skill(DARK_ESCAPE)
        elif not is_escaping and not gw.skills.has_effect("DASH") and can_use(DASH, 10):
            gw.skills.start_skill(DASH)

        if gw.skills.has_effect("CRIPPLED") and can_use(I_AM_UNSTOPPABLE, 5):
            gw.skills.start_skill(I_AM_UNSTOPPABLE)

    def use_shadow_form(self):
        if gw.agents.player().is_casting or not can_use(SHADOW_FORM, 20):
            return
        if gw.now() - self.shadow_form_at <= SHADOW_FORM_AGAIN:
            return
        if gw.skills.start_skill(DEADLY_PARADOX):
            self.paradox_at = gw.now()
        gw.skills.start_skill(SHADOW_FORM)
        self.shadow_form_at = gw.now()
        # Until the casting can be seen, or the next step would end it
        until = gw.now() + 0.3
        while not gw.agents.player().is_casting and gw.now() < until:
            gw.sleep(0.02)


def go_to_loot():
    """When something is in the way to a chest or an item. As in the original, it does nothing before a chest is open."""
    item = next(iter(gw.items.on_ground()), None)
    if item is not None:
        get_past(item.position)


def get_past(point):
    """Teleports with both skills for that, and then takes a step to the right. It waits until the skills are cast: the step
    would end them."""
    x, y = gw.agents.player().position
    if can_use(HEART_OF_SHADOW, 5):
        gw.skills.use_skill(HEART_OF_SHADOW, foe_behind(tuple(point)))
        gw.sleep_about(0.1)
    if can_use(DEATHS_CHARGE, 5):
        foe = foe_ahead(point)
        if foe is not None:
            gw.skills.use_skill(DEATHS_CHARGE, foe)
            gw.sleep_about(0.1)
    to_x, to_y = point
    distance = math.dist((x, y), (to_x, to_y))
    if distance >= 1:
        beside = SIDE_STEP / distance
        gw.move.start((x + (to_y - y) * beside, y - (to_x - x) * beside))
        gw.sleep_about(0.1)
    gw.move.start(point)
    gw.sleep_about(0.1)


def foe_ahead(point):
    """The one furthest away that Death's Charge can reach, and that is well on the way to the point."""
    far = gw.agents.player().distance_to(point)
    ahead = [foe for foe in gw.agents.foes(SPELLCAST) if far - foe.distance_to(point) >= 300]
    return ahead[-1] if ahead else None
