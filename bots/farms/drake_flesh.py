"""Pulls two groups of drakes together in The Floodplain of Mahnkelon, and kills them with one Whirlwind Attack.

Ported from src/farms/DrakeFlesh.au3 of BotsHub, by caustic-kronos, Copyright 2026 caustic-kronos, Apache License 2.0.
Changed: written in Python for Rust4GW.
"""

import gw
from gw import SPIRIT

WAY_OUT = [(-15400, 9250), (-15300, -9000)]
WAY_BACK = [(-15300, 9000), (-15400, 9250)]

# The skills of the build in the JSON file
MARK_OF_PAIN = 1
I_AM_UNSTOPPABLE = 2
PROTECTORS_DEFENSE = 3
HUNDRED_BLADES = 4
WARY_STANCE = 5
EBON_BATTLE_STANDARD_OF_HONOR = 6
SOLDIERS_DEFENSE = 7
WHIRLWIND_ATTACK = 8
# Full for Whirlwind Attack
FULL_ADRENALINE = 130

KOSS = 1
ENDURING_HARMONY = 1
MAKE_HASTE = 2
HELP_ME = 3
BLADETURN_REFRAIN = 4

TAHLKORA = 2
MARK_OF_PROTECTION = 1

# Where the heroes wait
AWAY = (-18300, 3600)
SECOND_GROUP = (-7950, 11500)
# The original has no limit for any of its waits
LIMIT = 30


def run(gw):
    if len(gw.party.heroes()) < 2:
        raise gw.Error("this farm needs Koss and Tahlkora")
    gw.travel.leave_outpost(WAY_OUT, "THE_FLOODPLAIN_OF_MAHNKELON", WAY_BACK)
    gw.step(1, 4, "First group")
    get_faster()
    pull_first_group()
    gw.step(2, 4, "Second group")
    pull_second_group()
    gw.step(3, 4, "Killing the drakes")
    kill_drakes()
    gw.step(4, 4, "Picking up loot")
    gw.sleep_about(1)
    gw.items.pick_up_items()


def get_faster():
    me = gw.agents.player()
    gw.move.start((-14050, 8650))
    for skill in (ENDURING_HARMONY, MAKE_HASTE, HELP_ME):
        gw.skills.use_hero_skill(KOSS, skill, me)
        gw.sleep(0.05)
    gw.skills.start_hero_skill(TAHLKORA, MARK_OF_PROTECTION, me)
    gw.skills.use_hero_skill(KOSS, BLADETURN_REFRAIN, me)
    gw.party.flag_hero(KOSS, AWAY)
    gw.party.flag_hero(TAHLKORA, AWAY)


def pull_first_group():
    gw.move.run_to((-13120, 8930))
    drakes = gw.agents.foes()
    if not drakes:
        raise gw.Error("there are no drakes: the quest Drakes on the Plain is needed")
    gw.skills.force_skill(MARK_OF_PAIN, drakes[0])
    gw.sleep(0.05)
    # Not too late, so that Enduring Harmony still works on it
    gw.skills.use_skill(I_AM_UNSTOPPABLE)
    # Aside, to get past the drakes
    sidestep(-150, 175)
    gw.move.run_to((-12100, 10400))
    gw.move.run_to((-10650, 10500))


def pull_second_group():
    # Of the drakes there, the one nearest to the player
    drakes = gw.agents.foes(SPIRIT, SECOND_GROUP)
    target = min(drakes, key=gw.agents.player().distance_to, default=None)
    if target is None:
        raise gw.Error("the second group of drakes is not there")
    gw.move.run_to((-9800, 11250))
    gw.move.aggro(target)

    # To a place where the drakes come close together
    if gw.agents.player().position.x >= -8400:
        # Too far east for the others
        gw.move.run_to((-8235, 11500))
        return
    # Aside, to get past the drakes behind the player
    sidestep(-100, 200)
    if gw.agents.player().position.x > -9100:
        gw.move.run_to((-9410, 12015))
    else:
        gw.move.run_to((-10200, 11750))


def sidestep(x, y):
    at = gw.agents.player().position
    gw.move.run_to((at.x + x, at.y + y))


def kill_drakes():
    gw.skills.use_skill(PROTECTORS_DEFENSE)
    gw.sleep(0.05)
    gw.skills.use_skill(HUNDRED_BLADES)
    gw.sleep(0.05)
    wait_for_energy(10)
    gw.skills.use_skill(WARY_STANCE)
    # For the standard, Soldier's Defense and Mark of Pain
    wait_for_energy(25)
    gw.skills.use_skill(EBON_BATTLE_STANDARD_OF_HONOR)
    gw.sleep(0.05)
    gw.skills.use_skill(SOLDIERS_DEFENSE)

    gw.wait_until("Mark of Pain", LIMIT, lambda: gw.skills.is_recharged(MARK_OF_PAIN), 0.1, alive=True)
    wait_for_energy(10)
    drakes = gw.agents.foes()
    # Another one than the first time
    unmarked = [drake for drake in drakes if not drake.is_hexed]
    for drake in (unmarked or drakes)[:1]:
        gw.skills.use_skill(MARK_OF_PAIN, drake)
    gw.sleep(0.05)

    # It should be full already
    gw.wait_until("adrenaline", LIMIT, has_full_adrenaline, 0.05, alive=True)
    # Until it was used
    while has_full_adrenaline() and (drakes := gw.agents.foes()):
        gw.skills.use_skill(WHIRLWIND_ATTACK, drakes[0])
        gw.sleep_about(0.25)
        gw.agents.check_alive()


def wait_for_energy(points):
    gw.wait_until(f"{points} energy", LIMIT, lambda: gw.agents.player().energy >= points, alive=True)


def has_full_adrenaline():
    return gw.skills.skillbar()[WHIRLWIND_ATTACK - 1].adrenaline >= FULL_ADRENALINE
