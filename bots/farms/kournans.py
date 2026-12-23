"""Surrounds the Kournans in Sunward Marches with spirits before they are foes, and kills them at once with earth magic.

Ported from src/farms/Kournans.au3 of BotsHub, by caustic-kronos and Gahais, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import EARSHOT

WAY_OUT = [(-1500, 2000), (-600, 3700), (0, 5000)]
WAY_BACK = [(-200, 4350), (-500, 3500)]

# It has to be new in each run: with it, the Kournans are there
QUEST = "FISH_IN_A_BARREL"

# The skills of the build in the JSON file
INTENSITY = 1
EBON_BATTLE_STANDARD_OF_HONOR = 2
MINDBENDER = 3
EARTHQUAKE = 4
DRAGONS_STOMP = 5
DEATHS_CHARGE = 6
AFTERSHOCK = 7
SHOCKWAVE = 8

RANGER = 1
EDGE_OF_EXTINCTION = 1
LACERATE = 2
BRAMBLES = 3
NATURES_RENEWAL = 4
PESTILENCE = 6

RITUALIST = 2
RITUAL_LORD = 1
EARTHBIND = 2
VITAL_WEAPON = 3

MARGRID = (1250, 7300)
KOURNANS = (9600, -650)
FAR_AWAY = (16000, -7000)

# A spirit takes about 3 s. An order before that would interrupt it
SPIRIT_TIME = 4


def run(gw):
    gw.quests.abandon(QUEST)
    gw.travel.leave_outpost(WAY_OUT, "COMMAND_POST", WAY_BACK)
    gw.step(1, 5, "Taking the quest of Margrid")
    gw.move.run_to(MARGRID)
    gw.npc.talk(MARGRID)
    gw.quests.take(QUEST)
    gw.sleep_about(0.5)
    gw.step(2, 5, "Going to the Kournans")
    go_there()
    gw.step(3, 5, "Calling spirits")
    call_spirits()
    gw.step(4, 5, "Killing the Kournans")
    kill()
    gw.step(5, 5, "Picking up loot")
    gw.items.pick_up_items()


def go_there():
    for to in [(800, 6500), (-1000, 6300), (-3200, 9000)]:
        gw.move.run_to(to)
    gw.travel.exit_to((-4000, 10000), "SUNWARD_MARCHES")
    gw.move.run_to((13500, -4000))
    gw.move.run_to((11500, -2500))


def call_spirits():
    # Close enough for the spirits, but not so close that the Kournans become foes
    gw.move.approach(kournans()[0], 2 * EARSHOT)
    safe = gw.agents.player().position
    gw.party.flag_party(safe)
    gw.sleep_about(2)

    # Now they shall become foes. Then there are a few seconds before they come
    gw.move.approach(kournans()[-1], EARSHOT - 50)
    gw.move.run_to(safe)

    gw.skills.use_hero_skill(RITUALIST, VITAL_WEAPON, gw.agents.player())
    spirit(RANGER, EDGE_OF_EXTINCTION)
    gw.skills.start_hero_skill(RITUALIST, RITUAL_LORD)
    spirit(RANGER, BRAMBLES)
    gw.skills.start_hero_skill(RITUALIST, EARTHBIND)
    spirit(RANGER, LACERATE)
    spirit(RANGER, NATURES_RENEWAL)
    spirit(RANGER, PESTILENCE)
    # Away, so that the heroes get none of the loot
    gw.party.flag_party(FAR_AWAY)


def kournans():
    """Those who stand there, foes or not yet, the nearest to the player first."""

    def is_one(agent):
        is_alive = agent.kind == "living" and not agent.is_dead and agent.health > 0
        is_other = agent.allegiance not in ("team", "spirit") and not agent.is_spirit
        return is_alive and is_other and agent.distance_to(KOURNANS) <= EARSHOT

    found = sorted(filter(is_one, gw.agents.all()), key=gw.agents.player().distance_to)
    if not found:
        raise gw.Error("there are no Kournans: the quest Fish in a Barrel must not be completed")
    return found


def spirit(hero, skill):
    gw.skills.start_hero_skill(hero, skill)
    gw.sleep_about(SPIRIT_TIME)
    gw.agents.check_alive()


def kill():
    gw.skills.use_skill(INTENSITY)
    gw.skills.use_skill(MINDBENDER)
    middle = gw.agents.middle_of_foes(KOURNANS, EARSHOT)
    if middle is None:
        raise gw.Error("the Kournans did not become foes")
    target = gw.agents.foes(around=middle)[0]
    gw.move.approach(target)
    gw.sleep(0.05)
    gw.skills.use_skill(EBON_BATTLE_STANDARD_OF_HONOR)
    gw.skills.use_skill(EARTHQUAKE, target)
    # Only begins it: Intensity is used while the casting goes on
    gw.skills.use_skill(DRAGONS_STOMP, target, timeout=0)
    gw.sleep(1.5)
    gw.skills.use_skill(INTENSITY)
    gw.sleep(1.5)
    gw.skills.use_skill(DEATHS_CHARGE, target)
    gw.skills.use_skill(AFTERSHOCK)
    gw.skills.use_skill(SHOCKWAVE)
    gw.sleep_about(2)
    gw.agents.check_alive()
