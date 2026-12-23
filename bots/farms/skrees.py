"""Gathers the skrees of Forum Highlands behind the player, and kills them with Whirling Defense and the spirits of a hero.

Ported from src/farms/Skrees.au3 of BotsHub, by caustic-kronos, Copyright 2026 caustic-kronos, Apache License 2.0.
Changed: written in Python for Rust4GW.
"""

import gw
from gw import COMPASS, NEARBY, SPELLCAST

WAY_OUT = [(-2000, 14450), (-2200, 14550)]
WAY_BACK = [(-2150, 14500), (-2000, 14500)]

# The skills of the build in the JSON file
SHROUD_OF_DISTRESS = 1
GREAT_DWARF_ARMOR = 2
DWARVEN_STABILITY = 3
MENTAL_BLOCK = 4
ESCAPE = 5
WHIRLING_DEFENSE = 6
DEATHS_CHARGE = 7
HEART_OF_SHADOW = 8

RANGER = 1
EDGE_OF_EXTINCTION = 1
WINNOWING = 2
FROZEN_SOIL = 3
SOOTHING = 4

PARAGON = 2
VOCAL_WAS_SOGOLON = 1
FALL_BACK = 2
ENDURING_HARMONY = 3
THEYRE_ON_FIRE = 4
BLADETURN_REFRAIN = 5
BRACE_YOURSELF = 6
STAND_YOUR_GROUND = 7
CAUTERY_SIGNET = 8

# About 2 s of walking between them, less with Escape
SPOTS = [
    (-6900, 6300),
    (-7350, 6700),
    (-7800, 7000),
    (-8350, 7200),
    (-8900, 7300),
    (-9500, 7200),
    (-10050, 7150),
    (-10600, 7000),
    (-11050, 6600),
    (-11500, 6200),
    (-11900, 5800),
    (-12000, 5250),
    (-12000, 4700),
    (-11350, 4700),
    (-10800, 4900),
    (-10300, 5150),
    (-9900, 5400),
    (-9500, 5700),
    (-9050, 5450),
]
# The spirits come towards the end: before which spot. The original has other names for these three places of the hero, and so
# means another order than it uses. This is the one it uses
SPIRITS = {9: FROZEN_SOIL, 11: EDGE_OF_EXTINCTION, 13: WINNOWING}
HEROES_LEAVE_AT = 15

KILL_LIMIT = 22


def run(gw):
    gw.travel.leave_outpost(WAY_OUT, "FORUM_HIGHLANDS", WAY_BACK)
    gw.step(1, 4, "Running there")
    run_there()
    prepare()
    gw.step(2, 4, "Gathering the skrees")
    gather()
    gw.step(3, 4, "Killing them")
    kill()
    gw.step(4, 4, "Picking up loot")
    gw.sleep_about(1)
    gw.items.pick_up_items(COMPASS, keep_up)
    gw.items.open_chests(COMPASS, keep_up)
    gw.agents.check_alive()


def run_there():
    for shout in (VOCAL_WAS_SOGOLON, FALL_BACK):
        gw.skills.use_hero_skill(PARAGON, shout)
        gw.sleep(0.05)
    together_to((-4600, 8000))
    gw.sleep(1)
    gw.skills.use_hero_skill(PARAGON, FALL_BACK)
    together_to((-6000, 6200))
    gw.sleep(1)
    flag_heroes((-7400, 5400))
    gw.move.run_to((-6750, 6150))
    gw.sleep(1)


def together_to(point):
    flag_heroes(point)
    gw.move.run_to(point)


def flag_heroes(point):
    gw.party.flag_hero(RANGER, point)
    gw.party.flag_hero(PARAGON, point)


def prepare():
    me = gw.agents.player()
    gw.skills.start_hero_skill(PARAGON, ENDURING_HARMONY, me)
    use(SHROUD_OF_DISTRESS)
    gw.skills.start_hero_skill(PARAGON, THEYRE_ON_FIRE)
    use(GREAT_DWARF_ARMOR)
    # Only begins: the hero does its part at the same time
    gw.skills.use_skill(DWARVEN_STABILITY, timeout=0)
    gw.skills.use_hero_skill(PARAGON, BLADETURN_REFRAIN, me)
    gw.sleep(0.05)
    gw.skills.start_hero_skill(PARAGON, BRACE_YOURSELF, me)
    use(MENTAL_BLOCK)
    gw.skills.start_hero_skill(RANGER, SOOTHING)
    gw.skills.start_hero_skill(PARAGON, STAND_YOUR_GROUND)
    gw.skills.use_skill(ESCAPE)


def gather():
    for number, spot in enumerate(SPOTS):
        if number in SPIRITS:
            gw.skills.start_hero_skill(RANGER, SPIRITS[number])
        if number == HEROES_LEAVE_AT:
            flag_heroes((-2450, -1050))
        go_on_to(spot)
    for _ in range(9):
        keep_up()
        gw.sleep(0.5)
    gw.agents.check_alive()


def go_on_to(spot):
    # After about 4 s it goes on to the next one: something is in the way
    for tries in range(1, 17):
        me = gw.agents.player()
        if me.distance_to(spot) <= NEARBY:
            return
        if me.has_condition and gw.skills.has_effect("CRIPPLED"):
            gw.skills.start_hero_skill(PARAGON, CAUTERY_SIGNET)
        keep_up()
        gw.move.start(spot)
        gw.sleep(0.25)
        if me.health < 0.4:
            gw.move.unstick()
        if tries == 12:
            gw.skills.use_skill(HEART_OF_SHADOW)
        gw.agents.check_alive()


def kill():
    gw.skills.use_skill(WHIRLING_DEFENSE)
    skrees = gw.agents.foes(SPELLCAST)
    if not skrees:
        raise gw.Error("there are no skrees: the quest Desperate Measures is needed")
    bosses = [skree for skree in skrees if skree.is_boss]
    target = (bosses or skrees)[0]
    gw.skills.force_skill(DEATHS_CHARGE, target)

    began = gw.now()
    while gw.agents.foes_in_range(SPELLCAST) > 0 and gw.now() - began <= KILL_LIMIT:
        keep_up(WHIRLING_DEFENSE)
        # As in the original, this can put Escape in the place of Whirling Defense, but only if there is an item to pick up
        gw.items.pick_up_items(COMPASS, keep_up)
        gw.agents.attack(target)
        gw.sleep(0.5)
        gw.agents.check_alive()
        target = next(iter(gw.agents.foes()), target)
    gw.sleep(1)


def keep_up(last=ESCAPE):
    """Renews what has ended. While running that is Escape, and in the fight Whirling Defense."""
    names = {
        SHROUD_OF_DISTRESS: "SHROUD_OF_DISTRESS",
        GREAT_DWARF_ARMOR: "GREAT_DWARF_ARMOR",
        DWARVEN_STABILITY: "DWARVEN_STABILITY",
        MENTAL_BLOCK: "MENTAL_BLOCK",
        last: "ESCAPE" if last == ESCAPE else "WHIRLING_DEFENSE",
    }
    missing = [skill for skill, name in names.items() if not gw.skills.has_effect(name)]
    for skill in missing:
        gw.skills.use_skill(skill)


def use(skill):
    gw.skills.use_skill(skill)
    gw.sleep(0.05)
