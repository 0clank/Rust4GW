"""Fights the corsairs in the mission Moddok Crevice twice: those on the way, and those that Captain Bohseda brings.

Ported from src/farms/Corsairs.au3 of BotsHub, by caustic-kronos and Gahais, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import AREA, COMPASS, SPELLCAST, SPIRIT

MISSION_NPC = (-13875, -12800)
ENTER_MISSION = 0x84
BOHSEDA = (-9850, -7250)
BEGIN_THE_FIGHT = 0x85

# The skills of the build in the JSON file
DWARVEN_STABILITY = 1
WHIRLING_DEFENSE = 2
HEART_OF_SHADOW = 3
SHROUD_OF_DISTRESS = 4
TOGETHER_AS_ONE = 5
MENTAL_BLOCK = 6
FEIGNED_NEUTRALITY = 7
DEATHS_CHARGE = 8

DUNKORO = 1
MAKE_HASTE = 1
DERVISH = 2
WINNOWING = 1

# Furthest away from Bohseda
AWAY = (-13778, -10156)
# He and Dunkoro talk for so long, and nobody can talk to him before
TALK_TIME = 53
# The original has no limit for its waits
WAIT_LIMIT = 90


def run(gw):
    gw.travel.enter_mission(MISSION_NPC, [ENTER_MISSION])
    gw.step(1, 4, "Corsairs on the way")
    began = gw.now()
    pull_first_corsairs()
    gw.step(2, 4, "Waiting for Captain Bohseda")
    wait_for_bohseda(began)
    gw.step(3, 4, "Corsairs of Captain Bohseda")
    fight_at_bohseda()
    fight_the_rest()
    gw.step(4, 4, "Picking up loot")
    pick_up_loot()


def pull_first_corsairs():
    gw.skills.use_skill(DWARVEN_STABILITY)
    gw.sleep_about(0.1)
    gw.skills.use_skill(WHIRLING_DEFENSE)
    gw.sleep_about(0.1)
    gw.skills.start_hero_skill(DUNKORO, MAKE_HASTE, gw.agents.player())
    gw.sleep_about(0.1)
    gw.party.flag_hero(DUNKORO, AWAY)
    gw.party.flag_hero(DERVISH, (-10850, -7025))
    gw.move.run_to((-9050, -7000))
    # Away from him, and faster than walking
    bohseda = find_bohseda()
    if bohseda is not None:
        gw.skills.use_skill(HEART_OF_SHADOW, bohseda)
    gw.sleep_about(0.1)
    gw.move.run_to((-8020, -6500))
    gw.move.run_to((-7400, -4750))
    use_all_defenses()
    gw.move.run_to((-7300, -4500))

    gw.move.run_to((-8100, -6550))
    defend()
    gw.move.run_to((-8850, -6950))
    gw.wait_until("the corsairs", WAIT_LIMIT, corsairs_are_close, 0.5, alive=True)
    gw.skills.use_skill(HEART_OF_SHADOW, nearest_foe())
    defend()


def corsairs_are_close():
    if gw.agents.foes_in_range(SPELLCAST) > 0:
        return True
    defend()
    return False


def find_bohseda():
    others = [agent for agent in gw.agents.all() if agent.allegiance == "npc" and not agent.is_dead]
    return min(others, key=lambda agent: agent.distance_to(BOHSEDA), default=None)


def wait_for_bohseda(began):
    gw.skills.start_hero_skill(DERVISH, WINNOWING)
    gw.move.run_to((-9783, -7073), 0)

    def is_ready():
        if (
            gw.now() - began >= TALK_TIME
            and gw.skills.is_recharged(WHIRLING_DEFENSE)
            and gw.agents.player().energy >= 30
        ):
            return True
        only_together_as_one()
        return False

    gw.wait_until("Captain Bohseda", WAIT_LIMIT, is_ready, 0.5, alive=True)


def fight_at_bohseda():
    gw.party.flag_hero(DERVISH, AWAY)
    gw.skills.use_skill(DWARVEN_STABILITY)
    gw.sleep_about(0.05)
    use_all_defenses()
    gw.agents.check_alive()

    gw.move.run_to((-9730, -7350), 0)
    gw.npc.talk(BOHSEDA, dialogs=[BEGIN_THE_FIGHT])
    gw.skills.force_skill(WHIRLING_DEFENSE)
    gw.sleep_about(0.2)

    for second in range(8):
        defend()
        if second < 6:
            attack_nearest()
        gw.sleep_about(1)
        gw.agents.check_alive()


def fight_the_rest():
    corsairs = gw.agents.foes(around=(-8920, -6950))
    if corsairs:
        gw.skills.use_skill(DEATHS_CHARGE, corsairs[0])
    gw.move.cancel()
    gw.sleep_about(0.1)

    for second in range(28):
        if gw.agents.foes_in_range(AREA) == 0:
            break
        defend()
        if second > 3:
            attack_nearest()
        gw.sleep_about(1)
        gw.agents.check_alive()


def pick_up_loot():
    is_over = gw.agents.foes_in_range(SPIRIT) == 0
    # Several times, so that nothing is left even if some corsairs are still alive
    for _ in range(4):
        gw.items.pick_up_items(COMPASS, only_together_as_one if is_over else defend)
        gw.sleep_about(2)
        gw.agents.check_alive()


def nearest_foe():
    return next(iter(gw.agents.foes()), None)


def attack_nearest():
    foe = nearest_foe()
    if foe is not None:
        gw.agents.attack(foe)


def use_all_defenses():
    for skill in (SHROUD_OF_DISTRESS, TOGETHER_AS_ONE, MENTAL_BLOCK, FEIGNED_NEUTRALITY):
        use(skill)


def only_together_as_one():
    if gw.skills.is_recharged(TOGETHER_AS_ONE):
        use(TOGETHER_AS_ONE)


def defend():
    only_together_as_one()
    if gw.skills.is_recharged(MENTAL_BLOCK) and not gw.skills.has_effect("MENTAL_BLOCK"):
        use(MENTAL_BLOCK)
    for skill in (SHROUD_OF_DISTRESS, FEIGNED_NEUTRALITY):
        if gw.skills.is_recharged(skill):
            use(skill)


def use(skill):
    gw.skills.use_skill(skill)
    gw.sleep_about(0.05)
