"""Runs through Pongmei Valley as a dervish, past all foes, and opens the chests on the way.

Ported from src/runs/Pongmei.au3 of BotsHub, by caustic-kronos, with Gahais, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import AREA, COMPASS, SPELLCAST
from support import check_lockpicks, somebody_behind

WAY_OUT = [(-25366, 1524), (-26000, 2400), (-26200, 2800)]

# The skills of the build in the JSON file
DWARVEN_STABILITY = 1
ZEALOUS_RENEWAL = 2
PIOUS_HASTE = 3
DEATHS_CHARGE = 4
HEART_OF_SHADOW = 5
I_AM_UNSTOPPABLE = 6
DEADLY_PARADOX = 7
SHADOW_FORM = 8

# At the end of each way it looks for chests
WAYS = [
    [(22399, 1144), (20126, 1983), (17760, 266), (15405, -2025), (13314, -1374)],
    [(12947, 2289)],
    # The bridge of the Am Fah
    [(11499, 4242), (11839, 5966)],
    [(11703, 8854), (8529, 10036)],
    [(5485, 11048), (1597, 7802)],
    [(0, 5850), (-2223, 5916)],
    [(-7113, 4543)],
    [(-9318, 1204)],
    # The side of Echovald
    [(-12821, 2172)],
    [(-16938, 5153)],
    [(-17706, -1383)],
    [(-16347, -5139)],
    [(-13876, -5626)],
]

# How often the player stands still before Heart of Shadow is used, and before the point is left out
BLOCKED = 5
BLOCKED_END = 15
# The original has no limit for this one
POINT_LIMIT = 120


def run(gw):
    run_through_valley(Runner)


def run_through_valley(runner):
    check_lockpicks()
    gw.travel.leave_outpost(WAY_OUT, "PONGMEI_VALLEY")
    runner().run()


class Runner:
    def run(self):
        opened = 0
        for number, way in enumerate(WAYS, start=1):
            gw.step(number, len(WAYS), f"Spot {number}")
            for point in way:
                self.run_to(point)
            opened += gw.items.open_chests(COMPASS, self.survive)
            gw.agents.check_alive()
        gw.info(f"Opened {opened} chests")
        if opened == 0:
            raise gw.Error("no chest was opened")

    def run_to(self, point):
        """Goes on without having arrived if something is in the way, as the original."""
        until = gw.now() + POINT_LIMIT
        blocked = 0
        gw.move.start(point)
        while gw.agents.player().distance_to(point) > 100 and blocked < BLOCKED_END and gw.now() < until:
            self.each_step()
            if can_use(I_AM_UNSTOPPABLE, 5) and gw.skills.has_effect("CRIPPLED"):
                gw.skills.use_skill(I_AM_UNSTOPPABLE)
            if can_use(DEATHS_CHARGE, 5):
                foe = foe_ahead(point, SPELLCAST, 700)
                if foe is not None:
                    gw.skills.use_skill(DEATHS_CHARGE, foe)
            if can_use(SHADOW_FORM, 20) and foe_ahead(point, SPELLCAST + 350, 0) is not None:
                gw.skills.use_skill(I_AM_UNSTOPPABLE)
                use_shadow_form()
            self.speed_up()

            if not gw.agents.player().is_moving:
                blocked += 1
                gw.move.start(point)
            if (blocked > BLOCKED or self.is_dying()) and can_use(HEART_OF_SHADOW, 5):
                if blocked > BLOCKED:
                    blocked = 0
                gw.skills.use_skill(HEART_OF_SHADOW, self.find_behind(point))
            gw.sleep_about(0.25)
            gw.agents.check_alive()

    def survive(self):
        """On the way to chests and items."""
        self.each_step()
        foe = next(iter(gw.agents.foes()), None)
        if foe is None:
            return
        far = gw.agents.player().distance_to(foe)
        if far < AREA and can_use(I_AM_UNSTOPPABLE, 5):
            gw.skills.use_skill(I_AM_UNSTOPPABLE)
        if far < SPELLCAST + 200 and can_use(SHADOW_FORM, 20):
            use_shadow_form()

    # What the run with an assassin does in another way

    def each_step(self):
        pass

    def speed_up(self):
        has_ended = gw.skills.is_recharged(DWARVEN_STABILITY)
        if can_use(PIOUS_HASTE, 12 if has_ended else 7):
            if has_ended:
                gw.skills.use_skill(DWARVEN_STABILITY)
            gw.skills.use_skill(ZEALOUS_RENEWAL)
            gw.sleep_about(0.05)
            gw.skills.use_skill(PIOUS_HASTE)

    def is_dying(self):
        return False

    def find_behind(self, point):
        return somebody_behind(point)


def can_use(skill, energy):
    return gw.agents.player().energy >= energy and gw.skills.is_recharged(skill)


def use_shadow_form():
    gw.skills.use_skill(DEADLY_PARADOX)
    gw.sleep_about(0.05)
    gw.skills.use_skill(SHADOW_FORM)


def foe_ahead(point, distance, ahead):
    """A foe this close to the player, and more than `ahead` closer to the point."""
    far = gw.agents.player().distance_to(point)
    return next((foe for foe in gw.agents.foes(distance) if far - foe.distance_to(point) > ahead), None)
