"""Pulls the raptors of Riven Earth together in their cave, and kills them with one Whirlwind Attack.

Ported from src/farms/Raptors.au3 of BotsHub, by Rattiev, based on the Vaettir bot by gigi, changed by Night and Gahais,
Apache License 2.0. Changed: written in Python for Rust4GW, without the build for dervishes, which does not survive.
"""

import gw
from gw import AREA, COMPASS, EARSHOT, SPELLCAST

WAY_OUT = [(19700, 16800), (20084, 16854)]
WAY_BACK = [(-25800, -4150), (-26309, -4112)]

# The skills of the build in the JSON file
MARK_OF_PAIN = 1
I_AM_UNSTOPPABLE = 2
PROTECTORS_DEFENSE = 3
WARY_STANCE = 4
HUNDRED_BLADES = 5
SOLDIERS_DEFENSE = 6
WHIRLWIND_ATTACK = 7
SHIELD_BASH = 8
# Full for Whirlwind Attack
FULL_ADRENALINE = 130

PARAGON = 1
VOCAL_WAS_SOGOLON = 1
INCOMING = 2
FALL_BACK = 3
ENDURING_HARMONY = 4
MAKE_HASTE = 5
STAND_YOUR_GROUND = 6
CANT_TOUCH_THIS = 7
BLADETURN_REFRAIN = 8

TOWARDS_THE_ASURA = (-20000, 3000)
FIRST_RAPTORS = (-20042, -10251)
THROUGH_THE_CAVE = [
    (-20000, -10300),
    (-19500, -11500),
    (-20500, -12000),
    (-21000, -12200),
    (-21500, -12000),
    (-22000, -12000),
]
# Only until the boss has noticed the player
TO_THE_BOSS = [(-22300, -12000), (-22600, -12000)]

# The strike goes on while there are more than this
FEW_RAPTORS = 10
MOST_SURVIVORS = 4
# The original has no limit for this one
STRIKE_LIMIT = 60


def run(gw):
    gw.travel.leave_outpost(WAY_OUT, "RIVEN_EARTH", WAY_BACK)
    gw.step(1, 4, "Going to the cave")
    gw.skills.start_hero_skill(PARAGON, VOCAL_WAS_SOGOLON)
    gw.sleep_about(1.2)
    gw.skills.start_hero_skill(PARAGON, INCOMING)
    take_blessing()
    go_to_cave()
    gw.party.flag_party((-25309, -4212))
    gw.step(2, 4, "Gathering the raptors")
    gather()
    gw.step(3, 4, "Killing them")
    prepare_strike()
    strike()
    gw.step(4, 4, "Picking up loot")
    gw.sleep_about(1)
    gw.items.pick_up_items(COMPASS, survive)
    gw.sleep_about(0.25)
    gw.agents.check_alive()
    survivors = gw.agents.foes_in_range(SPELLCAST)
    if survivors > MOST_SURVIVORS:
        raise gw.Error(f"{survivors} raptors survived")


def take_blessing():
    # The point is far out of sight from the entrance, so the original talks to the one it can see that is nearest to it
    people = [agent for agent in gw.agents.all() if agent.allegiance == "npc" and not agent.is_dead]
    asura = min(people, key=lambda agent: agent.distance_to(TOWARDS_THE_ASURA), default=None)
    try:
        if asura is None:
            raise gw.Error("there is nobody to be seen")
        gw.npc.take_title_blessing(asura, "asura")
    except gw.Error as error:
        gw.agents.check_alive()
        gw.warn(f"No blessing of the Asura: {error}")
    gw.sleep_about(0.35)


def go_to_cave():
    gw.move.start((-22015, -7502))
    gw.sleep_about(7)
    gw.skills.start_hero_skill(PARAGON, FALL_BACK)
    gw.sleep_about(0.5)
    gw.skills.use_skill(I_AM_UNSTOPPABLE)
    gw.move.run_to((-21333, -8384))
    me = gw.agents.player()
    gw.skills.start_hero_skill(PARAGON, ENDURING_HARMONY, me)
    gw.sleep_about(1.8)
    for skill, target in [(MAKE_HASTE, me), (STAND_YOUR_GROUND, None), (CANT_TOUCH_THIS, None)]:
        gw.skills.start_hero_skill(PARAGON, skill, target)
        gw.sleep_about(0.05)
    gw.skills.start_hero_skill(PARAGON, BLADETURN_REFRAIN, me)
    gw.move.start((-20930, -9480))


def gather():
    gw.agents.check_alive()
    gw.move.start((-20695, -9900))
    # Not the nearest to the player: that could be another boss who stands there at times
    raptors = gw.agents.foes(around=FIRST_RAPTORS)
    if not raptors:
        raise gw.Error("there are no raptors")
    gw.skills.use_skill(SHIELD_BASH)
    mark(raptors[0], 20)
    gw.sleep_about(0.25)

    for point in THROUGH_THE_CAVE:
        go_on_to(point)
    for point in TO_THE_BOSS:
        if not has_noticed_the_player(find_boss()):
            go_on_to(point)
    go_on_to((-22400, -12400) if has_noticed_the_player(find_boss()) else (-23300, -12050))


def go_on_to(point):
    if not gw.move.run_through(point, timeout=180, spread=10):
        raise gw.Error(f"did not get to {point} through the raptors")


def mark(target, limit):
    """Uses Mark of Pain, also if that is interrupted. Goes on without it in the end, as the original."""
    try:
        gw.skills.force_skill(MARK_OF_PAIN, target, limit)
    except gw.CommandLost:
        gw.warn("Mark of Pain was not used")


def find_boss():
    return next((foe for foe in gw.agents.foes() if foe.is_boss), None)


def has_noticed_the_player(boss):
    return boss is not None and boss.is_fighting


def prepare_strike():
    for skill in (I_AM_UNSTOPPABLE, PROTECTORS_DEFENSE, HUNDRED_BLADES, WARY_STANCE):
        gw.skills.use_skill(skill)
        gw.sleep_about(0.05)
    target = choose_target()

    for looks in range(1, 41):
        gw.agents.check_alive()
        if gw.skills.is_recharged(MARK_OF_PAIN) and are_together():
            break
        gw.sleep_about(0.25)
        if looks > 10:
            gw.move.unstick()
    if target is not None:
        mark(target, 10)

    gw.skills.use_skill(I_AM_UNSTOPPABLE)
    gw.skills.use_skill(SOLDIERS_DEFENSE)
    gw.sleep_about(0.05)


def choose_target():
    """One in the middle of them, that has no Mark of Pain from the first time."""
    raptors = gw.agents.foes()
    boss = find_boss()
    if boss is not None and boss.distance_to(gw.agents.player()) <= SPELLCAST:
        # Beside the boss, not the boss itself
        others = [raptor for raptor in raptors if raptor.id != boss.id]
        raptors = sorted(others, key=boss.distance_to)
    unmarked = [raptor for raptor in raptors if not raptor.is_hexed]
    return next(iter(unmarked or raptors), None)


def are_together():
    # Up to two may still be on their way
    return gw.agents.foes_in_range(AREA) >= gw.agents.foes_in_range(EARSHOT) - 2


def strike():
    until = gw.now() + 10
    while not has_full_adrenaline() and gw.now() < until:
        gw.agents.check_alive()
        gw.sleep_about(0.05)
    count = gw.agents.foes_in_range(EARSHOT)
    gw.info(f"Striking {count} raptors")
    gw.skills.use_skill(SHIELD_BASH)
    gw.sleep_about(0.05)

    # Again if it is interrupted
    until = gw.now() + STRIKE_LIMIT
    while gw.agents.foes_in_range(EARSHOT) > FEW_RAPTORS:
        if gw.now() > until:
            gw.warn("Whirlwind Attack did not kill them in time")
            return
        if has_full_adrenaline():
            gw.skills.use_skill(WHIRLWIND_ATTACK, next(iter(gw.agents.foes()), None))
        gw.sleep_about(0.25)
        gw.agents.check_alive()


def has_full_adrenaline():
    return gw.skills.skillbar()[WHIRLWIND_ATTACK - 1].adrenaline >= FULL_ADRENALINE


def survive():
    """While picking up items, as some raptors may still live."""
    energy = gw.agents.player().energy
    for skill in (I_AM_UNSTOPPABLE, SHIELD_BASH):
        if energy > 5 and gw.skills.is_recharged(skill):
            gw.skills.use_skill(skill)
            energy -= 5
    if energy > 5 and gw.skills.is_recharged(SOLDIERS_DEFENSE):
        gw.skills.use_skill(SOLDIERS_DEFENSE)
    elif energy > 10 and gw.skills.is_recharged(WARY_STANCE):
        gw.skills.use_skill(WARY_STANCE)
