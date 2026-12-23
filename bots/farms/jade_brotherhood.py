"""Lets Aiko's quest bring the Jade Brotherhood together in Bukdek Byway, and kills them with a scythe.

Ported from src/farms/JadeBrotherhood.au3 of BotsHub, by caustic-kronos and Gahais, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import EARSHOT, SPELLCAST

WAY_OUT = [(16106, 18497), (16500, 19400), (16551, 19860)]
WAY_BACK = [(-14000, -11000), (-14000, -11700)]

# It has to be new in each run: taking it brings the Jade Brotherhood
QUEST = "MISSING_DAUGHTER"

# The skills of the build in the JSON file
DRUNKEN_MASTER = 1
SAND_SHARDS = 2
MYSTIC_VIGOR = 3
VOW_OF_STRENGTH = 4
ARMOR_OF_SANCTITY = 5
STAGGERING_FORCE = 6
EREMITES_ATTACK = 7
DEATHS_CHARGE = 8

HERO = 1
VOCAL_WAS_SOGOLON = 1
INCOMING = 2
FALL_BACK = 3
ENDURING_HARMONY = 4
MAKE_HASTE = 5
STAND_YOUR_GROUND = 6
BLADETURN_REFRAIN = 8

AIKO = (-13923, -5098)
# Where the peasants fight, and the hero until the strike
MEETING = (-13262, -5486)
CROSSING = (-11303, -6545)
FAR_AWAY = (-8447, -10099)

AGGRO = SPELLCAST + 100
GROUP = 8
# For waiting and killing together, from the talk with Aiko on
TIME_LIMIT = 120
ENCHANTMENTS_LAST = 20.5


def run(gw):
    gw.quests.abandon(QUEST)
    gw.travel.leave_outpost(WAY_OUT, "BUKDEK_BYWAY", WAY_BACK)
    gw.step(1, 5, "Running to the crossing")
    run_to_crossing()
    end = gw.now() + TIME_LIMIT
    gw.step(2, 5, "Taking the quest of Aiko")
    take_quest()
    gw.step(3, 5, "Waiting until they stand together")
    wait_for_group(end)
    gw.step(4, 5, "Killing the Jade Brotherhood")
    kill(end)
    gw.step(5, 5, "Picking up loot")
    gw.sleep_about(1)
    gw.agents.check_alive()
    gw.items.pick_up_items()


def run_to_crossing():
    gw.skills.start_hero_skill(HERO, VOCAL_WAS_SOGOLON)
    gw.sleep_about(1.25)
    gw.skills.start_hero_skill(HERO, INCOMING)
    gw.sleep(0.05)
    gw.move.run_to((-10475, -9685))
    gw.skills.start_hero_skill(HERO, FALL_BACK)
    gw.move.run_to(CROSSING)
    gw.party.flag_party(CROSSING)
    gw.move.run_to((-11983, -6261))
    gw.skills.start_hero_skill(HERO, MAKE_HASTE, gw.agents.player())


def take_quest():
    gw.npc.talk(AIKO)
    gw.quests.take(QUEST)
    gw.move.start(CROSSING)
    gw.sleep_about(4.5)
    gw.agents.check_alive()


def wait_for_group(end, is_enough=lambda foes, waited: False):
    """Waits for all of them, or until `is_enough` says yes to the number that is there and the seconds since it began."""
    gw.sleep_about(4.5)
    began = gw.now()
    before = None
    unchanged = 0
    # Until nothing changes any more too, as some of them can stay behind. Aiko counts as a peasant
    while before is None or before[0] != GROUP or before[1] > 1:
        gw.agents.check_alive()
        if gw.now() > end:
            return
        gw.sleep_about(4.5)
        now = (gw.agents.foes_in_range(500, MEETING), peasants())
        gw.debug(f"{now[0]} foes stand together, {now[1]} peasants live")
        if is_enough(now[0], gw.now() - began):
            return
        unchanged = unchanged + 1 if now == before else 0
        if unchanged > 2:
            return
        before = now
    gw.agents.check_alive()


def peasants():
    def lives_there(agent):
        is_alive = not agent.is_dead and agent.health > 0
        return agent.allegiance == "npc" and is_alive and agent.distance_to(MEETING) <= 1200

    return sum(map(lives_there, gw.agents.all()))


def kill(end):
    me = gw.agents.player()
    gw.skills.start_hero_skill(HERO, INCOMING)
    use(DRUNKEN_MASTER)
    gw.skills.start_hero_skill(HERO, STAND_YOUR_GROUND)
    gw.sleep(0.05)
    gw.skills.start_hero_skill(HERO, ENDURING_HARMONY, me)
    use(SAND_SHARDS)
    gw.skills.start_hero_skill(HERO, BLADETURN_REFRAIN, me)

    middle = gw.agents.middle_of_foes(MEETING, EARSHOT)
    if middle is None:
        raise gw.Error("the Jade Brotherhood did not come")
    target = gw.agents.foes(around=middle)[0]
    gw.move.approach(target)
    # Away, so that the hero gets none of the loot
    gw.party.flag_party(FAR_AWAY)
    use(MYSTIC_VIGOR, 0.3)
    use(ARMOR_OF_SANCTITY, 0.3)
    gw.skills.use_skill(VOW_OF_STRENGTH)
    enchanted = gw.now()
    # For the energy
    gw.sleep_about(3.5)
    gw.skills.force_skill(DEATHS_CHARGE, target)
    gw.skills.force_skill(STAGGERING_FORCE)
    gw.skills.force_skill(EREMITES_ATTACK, target)

    foes = GROUP
    while foes > 0:
        gw.agents.check_alive()
        if gw.now() > end:
            gw.warn("Some of them still live, but the time is over")
            return
        energy = gw.agents.player().energy
        if foes > 1 and energy >= 6 and gw.skills.is_recharged(SAND_SHARDS):
            use(SAND_SHARDS)
            energy -= 5
        if energy >= 6 and gw.now() - enchanted > ENCHANTMENTS_LAST:
            use(VOW_OF_STRENGTH, 0.3)
            use(MYSTIC_VIGOR, 0.3)
            enchanted = gw.now()
            energy -= 10
        if energy >= 3 and gw.skills.is_recharged(ARMOR_OF_SANCTITY):
            use(ARMOR_OF_SANCTITY, 0.3)
        nearest = gw.agents.foes()
        gw.sleep_about(0.25)
        if nearest:
            gw.agents.change_target(nearest[0])
            gw.agents.attack(nearest[0])
        gw.sleep_about(0.25)
        foes = gw.agents.foes_in_range(AGGRO)


def use(skill, pause=0.05):
    gw.skills.use_skill(skill)
    gw.sleep(pause)
