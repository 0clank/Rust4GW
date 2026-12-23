"""Pulls the kappas of The Undercity together under Shadow Form, while seven heroes heal from afar, and kills them.

Ported from src/farms/Kappa.au3 of BotsHub, by caustic-kronos, Copyright 2025 caustic-kronos, Apache License 2.0.
Changed: written in Python for Rust4GW.
"""

import gw
from gw import ADJACENT, AREA, NEARBY, SPELLCAST, SPIRIT

WAY_OUT = [(-4700, -19700), (-4800, -19900)]
WAY_BACK = [(19750, 17050), (19900, 17200)]

# The skills of the build in the JSON file
DWARVEN_STABILITY = 1
DEADLY_PARADOX = 2
SHADOW_FORM = 3
STORM_CHASER = 4
SHROUD_OF_DISTRESS = 5
DRYDERS_DEFENSES = 6
WHIRLING_DEFENSE = 7
EDGE_OF_EXTINCTION = 8

# The heroes. Mystic Healing is the first skill of each
MYSTIC_HEALING = 1
MORGAHN = 1
HAYDA = 2
CAUTERY_SIGNET = 2
FALL_BACK = 3
ENDURING_HARMONY = 4
MAKE_HASTE = 5
BLADETURN_REFRAIN = 4
BRACE_YOURSELF = 5
STAND_YOUR_GROUND = 6
NECROMANCER = 3
BLOOD_IS_POWER = 7
RANGER = 7
SERPENTS_QUICKNESS = 6
QUICKENING_ZEPHYR = 7
# They take turns, so that a cure or a heal comes all the time
HEALERS = [(4, 5, 3), (1, 2, 6)]

HEALING_PAUSE = 1.6
ZEPHYR_CAST_TIME = 2
ZEPHYR_DURATION = 75

# Where the kappas come together
BALL = (6350, 850)
# The original has no limit for these waits
BALL_LIMIT = 60
WHIRLING_LIMIT = 20


def run(gw):
    # The original counts from here too: conditions are only cured in the second half of the run
    survival = Survival()
    gw.travel.leave_outpost(WAY_OUT, "THE_UNDERCITY", WAY_BACK)
    gw.step(1, 5, "Running there")
    run_there()
    prepare(survival)
    gw.step(2, 5, "Past the afflicted and the Am Fah")
    for point in [(10750, 6000), (10750, 1500), (10000, 1000)]:
        gw.move.run_to(point, NEARBY, survival.look)
    gw.step(3, 5, "Pulling the kappas")
    survival.healing = Healing()
    pull(survival)
    gw.step(4, 5, "Killing them")
    kill(survival)
    gw.step(5, 5, "Picking up loot")
    gw.items.pick_up_items(while_walking=survival.look, leave=["green"])
    gw.items.open_chests(SPIRIT, survival.look, leave=["green"])
    gw.agents.check_alive()


def run_there():
    gw.skills.start_hero_skill(MORGAHN, FALL_BACK)
    gw.move.run_to((18000, 15500))
    gw.move.run_to((18000, 14000))
    gw.skills.start_hero_skill(HAYDA, FALL_BACK)
    gw.move.run_to((18000, 12000))
    gw.move.run_to((17750, 10200))
    gw.skills.start_hero_skill(MORGAHN, FALL_BACK)
    gw.move.run_to((15500, 10200))
    gw.move.run_to((14500, 8500))
    gw.skills.start_hero_skill(HAYDA, FALL_BACK)
    gw.move.run_to((12000, 6800))


def prepare(survival):
    me = gw.agents.player()
    # First, so that it renews Bladeturn Refrain later
    gw.skills.use_hero_skill(HAYDA, STAND_YOUR_GROUND)
    gw.skills.start_hero_skill(NECROMANCER, BLOOD_IS_POWER, me)
    gw.skills.start_hero_skill(MORGAHN, ENDURING_HARMONY, me)
    gw.skills.start_hero_skill(HAYDA, BLADETURN_REFRAIN, me)
    survival.look()
    gw.skills.start_hero_skill(HAYDA, BRACE_YOURSELF, me)
    gw.skills.start_hero_skill(MORGAHN, MAKE_HASTE, me)
    gw.skills.use_hero_skill(NECROMANCER, BLOOD_IS_POWER, me)
    gw.party.flag_party((13000, 6800))


def pull(survival):
    for point, pause in [((9000, 600), 0.5), ((7500, 1050), 0.5), ((7600, -750), 2), ((6550, 1050), 0.5)]:
        gw.move.run_to(point, NEARBY, survival.look)
        survival.only_heal_for(pause)
    gw.agents.check_alive()

    gw.move.run_to((5775, 850), while_running=survival.look)
    wait_for_ball(survival)
    gw.move.run_to((6400, 1200), while_running=survival.look)


def wait_for_ball(survival):
    until = gw.now() + BALL_LIMIT
    while gw.now() < until:
        kappas = gw.agents.foes(SPELLCAST, BALL)
        # The one furthest from the player, as in the original
        last = max(kappas, key=gw.agents.player().distance_to, default=None)
        if last is not None and last.distance_to(BALL) <= AREA:
            survival.only_heal_for(1.5)
            return
        survival.look(is_fighting=True)
        if not gw.skills.is_recharged(DEADLY_PARADOX) and gw.skills.is_recharged(DRYDERS_DEFENSES):
            # Shadow Form has just been renewed, but without this one
            gw.skills.use_skill(DRYDERS_DEFENSES)
        survival.only_heal_for(0.5)
        gw.agents.check_alive()
    gw.warn("The kappas did not come together in time")


def kill(survival):
    middle = gw.agents.middle_of_foes(BALL, AREA)
    if middle is None:
        raise gw.Error("there are no kappas: the quest The Challenge is needed")
    gw.move.run_to(middle, ADJACENT, survival.look)
    until = gw.now() + WHIRLING_LIMIT
    while gw.skills.is_recharged(WHIRLING_DEFENSE):
        gw.agents.check_alive()
        if gw.now() > until:
            raise gw.Error("Whirling Defense could not be used")
        gw.skills.use_skill(WHIRLING_DEFENSE)
        gw.sleep_about(0.05)
        survival.look(is_fighting=True)
    for _ in range(6):
        survival.look(is_fighting=True)
        survival.only_heal_for(0.5)
    gw.skills.use_skill(EDGE_OF_EXTINCTION)
    gw.agents.check_alive()

    for _ in range(6):
        if gw.agents.foes_in_range(NEARBY) == 0:
            break
        survival.look(is_fighting=True)
        survival.only_heal_for(0.5)
        gw.agents.check_alive()
    finish_off(survival)
    survival.only_heal_for(1)


def finish_off(survival):
    until = gw.now() + 15
    while gw.now() < until:
        kappas = gw.agents.foes(NEARBY)
        if not kappas or kappas[0].health >= 0.2:
            return
        survival.look(is_fighting=True)
        gw.agents.attack(kappas[0])
        survival.only_heal_for(0.5)
        gw.agents.check_alive()


class Survival:
    """Keeps the player alive. Somebody has to look all the time."""

    def __init__(self):
        self.began = gw.now()
        self.shadow_form = None
        self.shroud = None
        self.cured = None
        self.curer = MORGAHN
        # From the kappas on
        self.healing = None

    def look(self, is_fighting=False):
        if self.healing is not None:
            self.healing.look()
        self.cure()
        if self.shadow_form is None or gw.now() - self.shadow_form > 20:
            self.renew_shadow_form(DRYDERS_DEFENSES if is_fighting else STORM_CHASER)
        if self.shroud is None or gw.now() - self.shroud > 62 and gw.agents.player().energy >= 10:
            gw.skills.use_skill(SHROUD_OF_DISTRESS)
            gw.sleep(0.05)
            self.shroud = gw.now()

    def only_heal_for(self, seconds):
        until = gw.now() + seconds
        while (left := until - gw.now()) > 0:
            if self.healing is not None:
                self.healing.look()
            gw.sleep(min(left, 0.1))

    def renew_shadow_form(self, stance):
        if gw.agents.player().energy >= 20:
            # Late in the casting, so that it still works when Shadow Form begins to recharge
            gw.skills.use_skill_with(SHADOW_FORM, DEADLY_PARADOX, 0.75)
        else:
            gw.skills.use_skill(SHADOW_FORM)
        self.shadow_form = gw.now()
        gw.skills.use_skill(DWARVEN_STABILITY)
        gw.sleep(0.05)
        gw.skills.use_skill(stance)
        gw.sleep(0.05)

    def cure(self):
        now = gw.now()
        # Not on the way there. The signet takes a second, so not again at once
        if now - self.began <= 75 or self.cured is not None and now - self.cured < 3:
            return
        if gw.agents.player().has_condition and gw.skills.is_recharged(CAUTERY_SIGNET, self.curer):
            gw.skills.start_hero_skill(self.curer, CAUTERY_SIGNET)
            self.curer = HAYDA if self.curer == MORGAHN else MORGAHN
            self.cured = now


class Healing:
    """Mystic Healing of all heroes in turns, faster with Quickening Zephyr. In the original a timer does it."""

    def __init__(self):
        self.next = gw.now() + HEALING_PAUSE
        self.turn = 0
        self.zephyr = None

    def look(self):
        now = gw.now()
        if now < self.next:
            return
        self.next = now + HEALING_PAUSE
        if self.zephyr is None:
            gw.skills.start_hero_skill(RANGER, SERPENTS_QUICKNESS)
            gw.sleep(0.1)
        if self.zephyr is None or now - self.zephyr > ZEPHYR_DURATION - 5:
            gw.skills.start_hero_skill(RANGER, QUICKENING_ZEPHYR)
            self.zephyr = gw.now()
        for hero in HEALERS[self.turn]:
            gw.skills.start_hero_skill(hero, MYSTIC_HEALING)
        if self.turn == 1 and now - self.zephyr > ZEPHYR_CAST_TIME + 0.5:
            gw.skills.start_hero_skill(RANGER, MYSTIC_HEALING)
        self.turn = 1 - self.turn
