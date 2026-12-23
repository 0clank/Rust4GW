"""Kills two Aatxes beside the entrance of the Underworld with the spirits of a ritualist, for ectoplasm.

Ported from src/missions/UnderworldPantheon.au3 of BotsHub, by kneemant, with Akiro/The Great Gree and Kronos, Copyright 2026
caustic-kronos, Apache License 2.0. Changed: written in Python for Rust4GW. Once a foe fights the player, it no longer waits
for energy or for a third Aatxe to leave.
"""

import gw
from gw import EARSHOT, LONGBOW, SPELLCAST
from realm import UNDERWORLD, enter

# The skills of the builds in the JSON file
BLOODSONG = 1
PAIN = 2
VAMPIRISM = 3
SIGNET_OF_SPIRITS = 4
ANGUISH = 5
SHADOWSONG = 6
PAINFUL_BOND = 7
ARMOR_OF_UNFEELING = 8

SPIRITS_AT = (1376, 7418)
WAIT_AT = (1000, 7500)
PULL_AT = (1000, 8000)
BEHIND_SPIRITS = (1487, 7632)
FIGHT_AT = (1458, 7491)

# The spirits cannot hold more
MOST_AATXES = 2
RECAST_EVERY = 5
# For all waits together, from the beginning of the run
WAIT_LIMIT = 2 * 60


def run(gw):
    play()


def play(with_scroll=False):
    until = gw.now() + WAIT_LIMIT
    gw.step(1, 5, "Entering the Underworld")
    enter(UNDERWORLD, with_scroll)
    gw.step(2, 5, "Placing the spirits")
    place_spirits(until)
    gw.step(3, 5, "Pulling two Aatxes")
    pull(until)
    gw.step(4, 5, "Killing the Aatxes")
    kill(until)
    gw.step(5, 5, "Picking up loot")
    gw.items.pick_up_items()
    gw.agents.check_alive()


def place_spirits(until):
    gw.move.run_to(SPIRITS_AT)
    for skill in (BLOODSONG, PAIN, VAMPIRISM):
        gw.skills.use_skill(skill)
        gw.sleep(0.5)
    # These last long enough to wait for energy
    wait_for_energy(30, until)
    for skill in (SIGNET_OF_SPIRITS, ANGUISH, SHADOWSONG):
        gw.skills.use_skill(skill)
        gw.sleep(0.25)


def pull(until):
    gw.move.run_to(WAIT_AT)
    gw.sleep(1)
    wait_for_few_aatxes(until)
    wait_for_energy(15, until)
    gw.move.run_to(PULL_AT)
    gw.sleep(0.25)
    gw.agents.check_alive()
    use_painful_bond(LONGBOW + 250)
    gw.sleep(0.25)
    gw.move.run_to(BEHIND_SPIRITS)


def kill(until):
    gw.skills.use_skill(ARMOR_OF_UNFEELING)
    gw.move.walk_and_fight(FIGHT_AT)
    gw.agents.check_alive()
    recast_at = gw.now() + RECAST_EVERY
    while foes := gw.agents.foes(SPELLCAST):
        check_time(until, "the Aatxes did not die")
        if gw.now() >= recast_at:
            gw.skills.use_skill(ARMOR_OF_UNFEELING)
            use_painful_bond(SPELLCAST)
            recast_at = gw.now() + RECAST_EVERY
        gw.agents.attack(foes[0])
        gw.sleep(0.5)
        gw.agents.check_alive()


def use_painful_bond(distance):
    foes = gw.agents.foes(distance)
    if foes:
        gw.skills.use_skill(PAINFUL_BOND, foes[0])


def wait_for_energy(points, until):
    while gw.agents.player().energy < points and not is_attacked():
        check_time(until, f"there were never {points} points of energy")
        gw.sleep(1)
    gw.agents.check_alive()


def wait_for_few_aatxes(until):
    while (count := gw.agents.foes_in_range(2000)) > MOST_AATXES and not is_attacked():
        check_time(until, f"{count} Aatxes stayed close, which is too many")
        gw.sleep(1)
        gw.agents.check_alive()
    if count < MOST_AATXES:
        gw.info(f"Only {count} Aatxes are close. Pulling the nearest one anyway")


def is_attacked():
    return any(foe.is_fighting for foe in gw.agents.foes(EARSHOT))


def check_time(until, why):
    gw.agents.check_alive()
    if gw.now() > until:
        raise gw.Error(f"{why} in time")
