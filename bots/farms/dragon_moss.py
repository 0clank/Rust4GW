"""Gathers the dragon moss at the entrance of Drazach Thicket under Shadow Form, and kills it with Whirling Defense.

Ported from src/farms/DragonMoss.au3 of BotsHub, by caustic-kronos, Gahais and Az, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import AREA, NEARBY

WAY_OUT = [(-11400, -22650), (-11000, -24000)]
WAY_BACK = [(-11100, 19700), (-11300, 19900)]

# The skills of the build in the JSON file
DWARVEN_STABILITY = 1
STORM_CHASER = 2
SHROUD_OF_DISTRESS = 3
DEADLY_PARADOX = 4
SHADOW_FORM = 5
WAY_OF_PERFECTION = 6
DEATHS_CHARGE = 7
WHIRLING_DEFENSE = 8

# If the hero did not join, all orders to it do nothing
HERO = 1
INCOMING = 1
CANT_TOUCH_THIS = 3
MAKE_HASTE = 4
STAND_YOUR_GROUND = 5
EDGE_OF_EXTINCTION = 7
WINNOWING = 8

# The original has no limit for the wait
SHADOW_FORM_LIMIT = 60


def run(gw):
    gw.travel.leave_outpost(WAY_OUT, "DRAZACH_THICKET", WAY_BACK)
    gw.step(1, 4, "Running there")
    run_there()
    gw.step(2, 4, "Gathering the dragon moss")
    gather()
    gw.step(3, 4, "Killing it")
    kill()
    gw.step(4, 4, "Picking up loot")
    gw.sleep_about(1)
    gw.items.pick_up_items()


def run_there():
    gw.skills.start_hero_skill(HERO, INCOMING)
    use(DWARVEN_STABILITY)
    use(STORM_CHASER)
    gw.party.flag_hero(HERO, (-8350, 18400))
    gw.move.run_to((-8400, 18450))

    gw.skills.start_hero_skill(HERO, MAKE_HASTE, gw.agents.player())
    gw.party.flag_hero(HERO, (-6900, 17350))
    gw.move.run_to((-6350, 16750))
    # Before the dragon moss notices the player
    use(DEADLY_PARADOX)
    gw.skills.use_skill(SHADOW_FORM)
    gw.skills.start_hero_skill(HERO, CANT_TOUCH_THIS)
    gw.sleep(0.05)
    gw.skills.use_skill(WAY_OF_PERFECTION)
    gw.skills.start_hero_skill(HERO, STAND_YOUR_GROUND)
    gw.sleep(0.05)
    gw.skills.use_skill(SHROUD_OF_DISTRESS)
    gw.party.flag_hero(HERO, (-8700, 18300))
    gw.sleep(0.05)


def gather():
    gw.move.run_to((-5300, 15600), 0, keep_running)
    gw.skills.start_hero_skill(HERO, WINNOWING)
    gw.move.run_to((-6150, 18000), 0, keep_running)
    gw.skills.start_hero_skill(HERO, EDGE_OF_EXTINCTION)
    gw.sleep_about(2)

    gw.move.run_to((-6575, 18575), 0)
    gw.skills.use_skill(DWARVEN_STABILITY)
    # Away, so that the hero gets none of the loot
    gw.skills.start_hero_skill(HERO, INCOMING)
    gw.party.flag_hero(HERO, (-11300, 19500))
    gw.wait_until("Shadow Form", SHADOW_FORM_LIMIT, lambda: gw.skills.is_recharged(SHADOW_FORM), alive=True)
    use(DEADLY_PARADOX)
    use(SHADOW_FORM)
    gw.agents.check_alive()
    gw.sleep_about(1)


def kill():
    foes = gw.agents.foes()
    if not foes:
        raise gw.Error("there is no dragon moss: the quest A New Escort is needed")
    middle = gw.agents.middle_of_foes(foes[0], AREA)
    # Into the middle of them
    target = gw.agents.foes(around=middle)[0]
    gw.skills.force_skill(DEATHS_CHARGE, target)
    gw.sleep_about(0.2)
    gw.skills.force_skill(WHIRLING_DEFENSE)
    gw.sleep_about(0.2)

    for _ in range(16):
        if gw.agents.foes_in_range(NEARBY) == 0:
            break
        gw.skills.use_skill(SHADOW_FORM)
        gw.sleep_about(1)
        gw.agents.check_alive()


def keep_running():
    gw.skills.use_skill(STORM_CHASER)


def use(skill):
    gw.skills.use_skill(skill)
    gw.sleep(0.05)
