"""Levels a character before the Searing: with the first quests, Charr at the Gate, and Farmer Hamnet.

Ported from src/titles/LDOA.au3 of BotsHub, by Coaxx, with caustic-kronos, n1kn4x and Gahais, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import SPIRIT

ASCALON = "ASCALON_CITY_PRESEARING"
ASHFORD = "ASHFORD_ABBEY"
FOIBLES = "FOIBLES_FAIR"
LAKESIDE = "LAKESIDE_COUNTY"
WIZARDS_FOLLY = "WIZARDS_FOLLY"

LAST_LEVEL = 20
# Below this part of its health, the character travels away
LOW_HEALTH = 0.33
# Of the fights against single groups
WIDE = SPIRIT + 500
# In one run. The original has no end, but our runs begin in Ascalon
HAMNET_ROUNDS = 10

ASCALON_EXIT = [(7500, 5500), (7000, 5000)]
ASHFORD_EXIT = [(-11455, -6238), (-11037, -6240)]
FOIBLES_EXIT = [(356, 7834), (500, 7300)]

WORMS = [(-9550, -5500), (-9550, -4200), (-9550, -2900), (-9550, -1300), (-9450, -300)]

# GWA2_ID_Quests.au3: WAR_PREPARATIONS and TEST of each profession
QUESTS = {
    "mesmer": (217, 81),
    "necromancer": (218, 82),
    "elementalist": (219, 83),
    "monk": (220, 84),
    "warrior": (221, 85),
    "ranger": (222, 86),
}
TRAINER = (6187, 4085)
MESMERS_BURDEN = "A_MESMER_S_BURDEN"
SELECT_MESMERS_BURDEN = 0x804703
CHARR_AT_THE_GATE = "CHARR_AT_THE_GATE"
HAMNET = "VANGUARD_RESCUE_FARMER_HAMNET"


class LowHealth(Exception):
    pass


def run(gw):
    level = my_level()
    if level >= LAST_LEVEL:
        raise gw.Refused("the character has level 20 already, so there is nothing left to do")
    if level < 1:
        raise gw.Error("the level of the character cannot be read")
    try:
        play(level)
    except LowHealth:
        town = ASCALON if my_level() < 10 else FOIBLES
        gw.travel.travel_to(town)
        raise gw.Error("the health was below a third, so the character went back to the town")
    gw.info(f"The character has level {my_level()}")


def play(level):
    if level == 1:
        gw.step(level, LAST_LEVEL, "Level 1: first quests")
        prepare()
        level = my_level()
    if level == 1:
        gw.step(level, LAST_LEVEL, "Level 1: worms")
        kill_worms()
    elif level < 10:
        gw.step(level, LAST_LEVEL, f"Level {level}: Charr at the Gate")
        charr_at_the_gate()
    else:
        take_hamnet()
        reach_foibles()
        for _ in range(HAMNET_ROUNDS):
            level = my_level()
            if level >= LAST_LEVEL:
                break
            gw.step(level, LAST_LEVEL, f"Level {level}: Farmer Hamnet")
            rescue_hamnet()


# Level 1


def prepare():
    """Weapons, skills and the summoning stone. Its last quest stays in the log and shows that it is done."""
    if gw.quests.is_in_log(MESMERS_BURDEN):
        reach_ashford()
        return
    get_bonus_weapons()
    profession = gw.agents.player().profession
    if profession not in QUESTS:
        raise gw.Refused(f"there are no first quests for the profession {profession}")
    preparations, test = QUESTS[profession]

    # Sir Tydus gives some skills
    go(10399, 318)
    go(11004, 1409)
    take_quest(preparations, (11683, 3447))
    go(7607, 5552)
    gw.travel.exit_to((7175, 5229), LAKESIDE)

    go(6116, 3995)
    gw.items.use_consumables()
    trainer = nearest_npc(TRAINER)
    finish_quest(preparations, trainer)
    take_quest(test, trainer)
    go(4187, -948)
    fight_to((4207, -2892), WIDE)
    if profession == "monk":
        go(3868, -4330)
        # Gwen
        talk_to((3868, -4330))
    go(3771, -1729)
    go(6069, 3865)
    # The trainer may have walked on
    finish_quest(test, gw.agents.agent(trainer))

    go(2885, 7638)
    take_quest(MESMERS_BURDEN, (2885, 7638), [SELECT_MESMERS_BURDEN])
    gw.travel.travel_to(ASCALON)
    reach_ashford()


def get_bonus_weapons():
    if has_weapons() and gw.items.count_carried("IGNEOUS_SUMMONING_STONE") > 0:
        return
    gw.items.ask_for_bonus_items()
    gw.sleep_about(0.75)
    if not has_weapons():
        gw.warn("The account has no bonus weapons, so the character fights with what it has")
    if gw.items.count_carried("IGNEOUS_SUMMONING_STONE") == 0:
        gw.warn("There is no Igneous Summoning Stone")


def has_weapons():
    return gw.items.equip("LUMINESCENT_SCEPTER", 1) and gw.items.equip("SERRATED_SHIELD", 1)


def kill_worms():
    gw.travel.travel_to(ASHFORD)
    gw.travel.leave_outpost(ASHFORD_EXIT, LAKESIDE, resign=False)
    go(-10433, -6021)
    gw.items.use_consumables()
    for worm in WORMS:
        fight_to(worm)
        if my_level() >= 2:
            return


# Levels 2 to 9


def charr_at_the_gate():
    gw.travel.travel_to(ASCALON)
    if gw.quests.has_reward(CHARR_AT_THE_GATE):
        # Instead of taking the reward, so that it can be done again
        gw.quests.abandon(CHARR_AT_THE_GATE)
        gw.sleep_about(0.75)
    if not gw.quests.is_in_log(CHARR_AT_THE_GATE):
        go(7974, 6142)
        go(5668, 10667)
        take_quest(CHARR_AT_THE_GATE, (5668, 10667))

    gw.travel.leave_outpost(ASCALON_EXIT, LAKESIDE, resign=False)
    go(6220, 4470)
    wait(3)
    gw.items.use_consumables()
    go(3180, 6468)
    go(360, 6575)
    go(-3140, 9610)
    wait(6)
    go(-3640, 10930)
    wait(2)
    go(-3440, 10010)
    fight_to((-3753, 11131), WIDE)


# Levels 10 to 19


def take_hamnet():
    if not gw.quests.is_in_log(HAMNET):
        for x, y in [(9516, 7668), (9815, 7809), (10280, 7895), (10564, 7832)]:
            go(x, y)
        take_quest(HAMNET, (10564, 7832))
    if not gw.quests.is_in_log(HAMNET) or gw.quests.has_reward(HAMNET):
        raise gw.Refused("the quest Farmer Hamnet could not be taken. It is only offered on some days, so try again tomorrow")


def rescue_hamnet():
    gw.travel.travel_to(FOIBLES)
    gw.travel.leave_outpost(FOIBLES_EXIT, WIZARDS_FOLLY, resign=False)
    go(2200, 6000)
    gw.items.use_consumables()
    go(2550, 4500)
    gw.fight.kill_foes(call_target=False, chests=False, until=flee_if_weak)
    gw.agents.check_alive()
    gw.travel.resign_and_return(FOIBLES)


# Ways to the other towns, if the character has not been there yet


def reach_ashford():
    if can_travel(ASHFORD):
        return
    gw.info("Walking to Ashford Abbey")
    gw.travel.leave_outpost(ASCALON_EXIT, LAKESIDE, resign=False)
    go(2560, -2331)
    gw.items.use_consumables()
    go(-1247, -6084)
    go(-5310, -6951)
    go(-11026, -6238)
    gw.travel.exit_to((-11444, -6237), ASHFORD)


def reach_foibles():
    if can_travel(FOIBLES):
        return
    reach_ashford()
    gw.info("Walking to Foible's Fair")
    gw.travel.leave_outpost(ASHFORD_EXIT, LAKESIDE, resign=False)
    go(-11809, -12198)
    gw.items.use_consumables()
    go(-12893, -16093)
    go(-11566, -18712)
    go(-11246, -19376)
    go(-13738, -20079)
    gw.travel.exit_to((-14000, -19900), WIZARDS_FOLLY)
    go(8648, 17730)
    gw.items.use_consumables()
    go(7497, 15763)
    go(2840, 10383)
    go(1648, 7527)
    go(536, 7315)
    gw.travel.exit_to((320, 7950), FOIBLES)


def can_travel(town):
    try:
        gw.travel.travel_to(town)
    except gw.Error as reason:
        gw.info(f"No travel: {reason}")
        return False
    return True


# Used by all


def my_level():
    return gw.agents.player().level


def flee_if_weak():
    me = gw.agents.player()
    if not me.is_dead and me.health < LOW_HEALTH:
        raise LowHealth


def go(x, y):
    # Goes on from where the player is if something is in the way, as the original
    gw.move.run_to((x, y), while_running=flee_if_weak)


def wait(seconds):
    end = gw.now() + seconds
    while gw.now() < end:
        gw.agents.check_alive()
        flee_if_weak()
        gw.sleep(0.1)


def fight_to(to, range=1500):
    gw.move.walk_and_fight(to, range=range, until=flee_if_weak)
    gw.agents.check_alive()


def nearest_npc(at):
    npcs = [agent for agent in gw.agents.all() if agent.allegiance == "npc" and not agent.is_dead]
    if not npcs:
        raise gw.Error(f"nobody is near {at}")
    return min(npcs, key=lambda npc: npc.distance_to(at))


def talk_to(npc, dialogs=()):
    """The first quests are of use, but not needed: without one the run goes on, as in the original."""
    try:
        gw.npc.talk(npc, dialogs=dialogs)
        return True
    except gw.Error as reason:
        gw.agents.check_alive()
        gw.warn(f"Talking did not work: {reason}")
        return False


def take_quest(quest, npc, dialogs=()):
    if gw.quests.is_in_log(quest) or not talk_to(npc, dialogs):
        return
    try:
        gw.quests.take(quest)
    except gw.Error as reason:
        gw.warn(f"The quest {quest} was not taken: {reason}")


def finish_quest(quest, npc):
    # The log never shows a reward for these two: giving the answer finishes them
    if talk_to(npc or TRAINER, [0x800007 | quest << 8]) and gw.quests.is_in_log(quest):
        gw.warn(f"The quest {quest} is still in the log")
