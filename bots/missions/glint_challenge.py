"""Defends the baby dragon until the chest of the Brotherhood appears, and opens it.

Ported from src/missions/GlintChallenge.au3 of BotsHub, by Gahais, Copyright 2025 caustic-kronos, Apache License 2.0.
Changed: written in Python for Rust4GW.
"""

import gw
from dungeon import use
from gw import COMPASS, SPIRIT

IN_FRONT_OF_NPC = (2408, 3560)
NPC = (2480, 3586)
ENTER_MISSION = 0x86
MISSION = "GLINTS_CHALLENGE"
OUTPOST = "CENTRAL_TRANSFER_CHAMBER"

DEFENCE = (-4185, -75)
# A bit further apart than a spell with the range "nearby" reaches
HERO_PLACES = [(-4300, 125), (-4278, 346), (-3925, -200), (-4120, 75), (-3960, 216), (-4065, 310), (-3912, -14)]
AROUND_DRAGON = [(-3710, -635), (-3020, 20), (-3650, 775), (-4680, 775)]
CHEST = (-3184, 908)

BABY_DRAGON_MODEL = 1816
# It has always had this ID in a party of 8
BABY_DRAGON_AGENT = 19

PAUSE = 5
POINT_LIMIT = 60
# A few foes can fight with the dwarves for ever, far away from the dragon
FEW_FOES = 3
FEW_FOES_LIMIT = 150
DEFEAT_LIMIT = 15
END_LIMIT = 150


def run(gw):
    gw.step(1, 3, "Entering the challenge")
    gw.move.run_to(IN_FRONT_OF_NPC, timeout=POINT_LIMIT)
    gw.travel.enter_mission(NPC, [ENTER_MISSION])
    if not gw.map.is_on(MISSION):
        raise gw.Error("this is not Glint's Challenge")
    gw.step(2, 3, "Defending the baby dragon")
    take_positions()
    gw.sleep(PAUSE)
    chest = defend()
    gw.step(3, 3, "Opening the chest of the Brotherhood")
    loot(chest)
    gw.info("Waiting for the end of the challenge")
    try:
        gw.map.wait_for_map(OUTPOST, END_LIMIT)
    except gw.Timeout:
        gw.info("The challenge does not end by itself")


def take_positions():
    while_alive(lambda: gw.move.run_to(DEFENCE, timeout=POINT_LIMIT))
    for hero, place in enumerate(HERO_PLACES, 1):
        gw.party.flag_hero(hero, place)


def while_alive(work):
    """That the player dies does not end the challenge: the heroes can revive."""
    try:
        work()
    except gw.Error as error:
        if isinstance(error, gw.Interrupted) or not is_down():
            raise


def is_down():
    player = gw.agents.player()
    return player.is_dead or player.health <= 0


def defend():
    """Fights until the chest is there, and gives it."""
    few_since = None
    while not (chests := gw.items.chests(COMPASS, CHEST)):
        gw.sleep(PAUSE)
        check_challenge()
        gw.fight.kill_foes(until=is_dragon_dead)
        check_challenge()
        if not is_down():
            while_alive(lambda: gw.items.pick_up_items(SPIRIT))
        if gw.agents.foes_in_range(COMPASS) > FEW_FOES:
            few_since = None
        elif few_since is None:
            few_since = gw.now()
        elif gw.now() - few_since > FEW_FOES_LIMIT:
            gw.info("Looking for foes that do not come")
            sweep()
            few_since = None
        if not is_down():
            while_alive(lambda: gw.move.run_to(DEFENCE, timeout=POINT_LIMIT))
        check_challenge()
    return chests[0]


def check_map():
    if not gw.map.is_on(MISSION):
        raise gw.Error("the challenge is over too early")


def check_challenge():
    check_map()
    if gw.party.is_party_wiped():
        give_up("the party was wiped")
    if is_dragon_dead():
        give_up("the baby dragon died")


def is_dragon_dead():
    known = [agent for agent in gw.agents.all() if agent.model == BABY_DRAGON_MODEL and agent.allegiance != "foe"]
    dragon = known[0] if known else gw.agents.agent(BABY_DRAGON_AGENT)
    # It is gone some time after it has died
    return dragon is None or dragon.is_dead


def give_up(why):
    """The challenge ends by itself soon after a defeat, and only then can the player go on."""
    try:
        gw.map.wait_for_map(OUTPOST, DEFEAT_LIMIT)
    except gw.Timeout:
        pass
    raise gw.Error(why)


def sweep():
    gw.party.call_all_back()
    for point in AROUND_DRAGON:
        while_alive(lambda: gw.move.walk_and_fight(point))
    take_positions()


def loot(chest):
    gw.party.call_all_back()
    # Several times, as a command can be lost
    for _ in range(3):
        check_map()
        while_alive(lambda: gw.move.walk_and_fight(CHEST))
        while_alive(lambda: use(chest, "The chest"))
        gw.sleep_about(2.5)
        while_alive(gw.items.pick_up_items)
