"""Lets Aiko's quest bring the Jade Brotherhood together in Bukdek Byway, and kills them with the spells of an elementalist
and the spirits of three heroes.

Ported from src/farms/MissingDaughter.au3 of BotsHub, Copyright 2025 caustic-kronos, Apache License 2.0. Changed: written in
Python for Rust4GW.
"""

import gw
from gw import EARSHOT, LONGBOW
from jade_brotherhood import AIKO, FAR_AWAY, MEETING, QUEST, WAY_BACK, WAY_OUT, wait_for_group

# The skills of the build in the JSON file
EBON_BATTLE_STANDARD_OF_HONOR = 1
MINDBENDER = 2
INTENSITY = 3
EARTHQUAKE = 4
DRAGONS_STOMP = 5
RIDE_THE_LIGHTNING = 6
# The original calls it Shockwave, but its build has this one. It hurts those who were knocked down more
AFTERSHOCK = 7
MANTRA_OF_RESOLVE = 8

PYRE = 1
XANDRA = 2
MORGAHN = 3
SPIRITS_OF_PYRE = range(1, 7)
RITUAL_LORD = 1
EARTHBIND = 2
VITAL_WEAPON = 3
INCOMING = 1
FALL_BACK = 2

WEAPON_SET = 1
# Where the heroes are out of danger, and how far Xandra comes closer
SAFE = (-11471, -6140)
HALFWAY = (-12071, -5860)

GROUP_LIMIT = 130
# After this long, 7 are enough
SOON = 30
# And after this long, it begins with whoever is there
LATE = 45


def run(gw):
    gw.quests.abandon(QUEST)
    gw.travel.leave_outpost(WAY_OUT, "BUKDEK_BYWAY", WAY_BACK)
    gw.party.change_weapon_set(WEAPON_SET)
    gw.sleep_about(0.12)
    gw.step(1, 6, "Taking the heroes to a safe place")
    take_heroes_there()
    gw.step(2, 6, "Taking the quest of Aiko")
    take_quest()
    gw.step(3, 6, "Letting Pyre call the spirits")
    call_spirits()
    gw.step(4, 6, "Waiting until they stand together")
    wait_for_group(gw.now() + GROUP_LIMIT, lambda foes, waited: waited > LATE or waited > SOON and foes >= 7)
    gw.step(5, 6, "Killing the Jade Brotherhood")
    let_xandra_help()
    kill()
    gw.step(6, 6, "Picking up loot")
    gw.sleep_about(1)
    gw.agents.check_alive()
    gw.items.pick_up_items()


def take_heroes_there():
    gw.move.run_to((-10475, -9685))
    gw.move.run_to(SAFE)
    gw.party.flag_party(SAFE)
    gw.move.run_to((-11983, -6261))


def take_quest():
    gw.skills.use_skill(MANTRA_OF_RESOLVE)
    gw.sleep_about(0.1)
    gw.skills.use_skill(MINDBENDER)
    gw.skills.start_hero_skill(MORGAHN, INCOMING)
    gw.sleep(0.05)
    gw.npc.talk(AIKO, dialogs=[0x84])
    gw.quests.take(QUEST)
    gw.skills.start_hero_skill(MORGAHN, FALL_BACK)
    gw.skills.use_skill(MANTRA_OF_RESOLVE)
    gw.move.run_to((-12850, -5900))
    gw.move.run_to(SAFE)
    gw.party.flag_party(SAFE)
    gw.sleep_about(1.8)
    gw.agents.check_alive()


def call_spirits():
    for spirit in SPIRITS_OF_PYRE:
        gw.skills.start_hero_skill(PYRE, spirit)
        gw.sleep_about(4)
        gw.agents.check_alive()


def let_xandra_help():
    gw.party.flag_hero(XANDRA, HALFWAY)
    gw.sleep_about(1.7)
    finish_hero_skill(XANDRA, RITUAL_LORD)
    gw.sleep_about(0.22)
    if not finish_hero_skill(XANDRA, EARTHBIND):
        gw.warn("Xandra did not finish Earthbind")
    finish_hero_skill(XANDRA, RITUAL_LORD)
    gw.sleep_about(0.22)
    finish_hero_skill(XANDRA, VITAL_WEAPON, gw.agents.player())
    gw.sleep_about(0.3)

    # Away, so that the heroes get none of the loot. More than once, as a lost command would spoil it
    gw.skills.start_hero_skill(MORGAHN, INCOMING)
    gw.sleep_about(0.2)
    for hero in (PYRE, XANDRA, MORGAHN):
        gw.party.flag_hero(hero, FAR_AWAY)
    gw.sleep_about(0.25)
    gw.party.flag_party(FAR_AWAY)
    gw.sleep_about(0.9)
    gw.party.flag_party(FAR_AWAY)
    gw.sleep_about(1)
    gw.agents.check_alive()


def is_hero_casting(number, skill):
    """This skill, as the one before it may still be going on."""
    for hero in gw.party.heroes():
        if hero.number == number and hero.agent is not None:
            agent = gw.agents.agent(hero.agent)
            return agent is not None and agent.skill == gw.skills.skillbar(number)[skill - 1].skill
    return False


def finish_hero_skill(hero, skill, target=None):
    """Whether the hero was seen to use it. The next order would break it off before that."""
    gw.skills.start_hero_skill(hero, skill, target)
    if not happens(1.8, lambda: is_hero_casting(hero, skill) or not gw.skills.is_recharged(skill, hero)):
        return False
    return happens(5.5, lambda: not is_hero_casting(hero, skill))


def happens(seconds, what):
    """Whether it happens in this time."""
    until = gw.now() + seconds
    while gw.now() < until:
        if what():
            return True
        gw.sleep(0.05)
    return False


def nearest_foe(around=None):
    foes = gw.agents.foes(around=around)
    if not foes:
        raise gw.Error("there is nobody of the Jade Brotherhood")
    return foes[0]


def kill():
    middle = gw.agents.middle_of_foes(MEETING, 2 * EARSHOT)
    if middle is None:
        raise gw.Error("the Jade Brotherhood did not come")
    target = nearest_foe(middle)
    for _ in range(2):
        gw.agents.change_target(target)
        gw.move.approach(target)
        gw.sleep_about(0.22)
    gw.move.cancel()
    gw.skills.use_skill(MANTRA_OF_RESOLVE)
    gw.skills.use_skill(EBON_BATTLE_STANDARD_OF_HONOR)
    gw.sleep_about(1)
    gw.skills.use_skill(MINDBENDER)
    gw.sleep_about(1)
    gw.skills.use_skill(INTENSITY)
    # For the energy
    gw.sleep_about(6)

    # From here on, each spell is started while the one before it is still being cast
    target = nearest_foe()
    gw.agents.change_target(target)
    start(EARTHQUAKE, target)
    # The player goes a few steps first, and Dragon's Stomp would replace it until then
    if not happens(3, lambda: has_begun(EARTHQUAKE)):
        gw.warn("Earthquake was not seen to begin")
    gw.sleep_about(0.08)
    start(DRAGONS_STOMP, target)
    gw.sleep_about(3.1)
    # One second into Dragon's Stomp
    gw.sleep_about(1)
    start(INTENSITY)
    gw.sleep_about(0.06)
    ride_the_lightning()
    finish_them()
    gw.sleep_about(1)
    wait_for_the_rest()


def start(skill, target=None):
    gw.agents.check_alive()
    gw.skills.start_skill(skill, target)


def has_begun(skill):
    slot = gw.skills.skillbar()[skill - 1]
    return not slot.is_recharged or gw.agents.player().skill == slot.skill


def ride_the_lightning():
    # Whoever is the nearest. If all are dead by now, there is nothing left to do
    foes = gw.agents.foes()
    if not foes:
        return
    gw.agents.change_target(foes[0])
    start(RIDE_THE_LIGHTNING, foes[0])
    gw.sleep_about(0.09)
    start(RIDE_THE_LIGHTNING, foes[0])
    if not happens(2.8, lambda: has_begun(RIDE_THE_LIGHTNING)):
        gw.warn("Ride the Lightning was not seen to begin")
        gw.sleep_about(0.42)
    gw.sleep_about(0.18)


def finish_them():
    gw.agents.change_target(gw.agents.player())
    for _ in range(3):
        start(AFTERSHOCK)
        if happens(0.7, lambda: has_begun(AFTERSHOCK)):
            return
        gw.sleep_about(0.12)
    gw.warn("Aftershock was not seen to begin")
    gw.sleep_about(0.22)
    start(AFTERSHOCK)


def wait_for_the_rest():
    """Without fighting."""
    until = gw.now() + 8
    while foes := gw.agents.foes(LONGBOW):
        gw.agents.check_alive()
        if gw.now() > until:
            gw.warn("Some of them still live, but the time is over")
            return
        gw.agents.change_target(foes[0])
        gw.move.cancel()
        gw.sleep_about(0.25)
