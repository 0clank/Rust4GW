"""Clears a part of The Sulfurous Wastes on wurms, the junundu, for the Lightbringer and Sunspear titles.

Ported from src/farms/Lightbringer-Sunspear.au3 of BotsHub, by caustic-kronos, with Gahais,
Copyright 2025 caustic-kronos, Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import EARSHOT, SPELLCAST, SPIRIT

WAY_OUT = [(1527, -4114), (2200, -4900)]
WURM = (-615, 13450)

# The skills of the wurm
STRIKE = 1
SMASH = 2
BITE = 3
SIEGE = 4
TUNNEL = 5
WAIL = 7
# Adrenaline with which Junundu Smash is ready
SMASH_ADRENALINE = 130
# For hammer, wand and staff. The original says 1.3 for axe, daggers and sword, and 1.5 for scythe and spear
ATTACK_TIME = 1.7

# How far around its point a group may be
GROUP_RANGE = 1650
# The original leaves out the second group of Margonites: there, heroes can get on land and off their wurms.
# In its list some names stand twice or at the place of another group
GROUPS = [
    ((-800, 12000), "First Undead Group 1"),
    ((-1700, 9800), "First Undead Group 2"),
    ((-3000, 10900), "Second Undead Group 1"),
    ((-4500, 11500), "Second Undead Group 2"),
    ((-5500, 11250), "Second Undead Group 3"),
    ((-13250, 6750), "Third Undead Group"),
    ((-22000, 9000), "First Margonite Group 1"),
    ((-22350, 11100), "First Margonite Group 2"),
    ((-19000, 5700), "Djinn Group Group 1"),
    ((-20800, 600), "Djinn Group Group 2"),
    ((-22000, -1200), "Djinn Group Group 3"),
    ((-21500, -6000), "Undead Ritualist Boss Group 1"),
    ((-20400, -7400), "Undead Ritualist Boss Group 2"),
    ((-19500, -9500), "Undead Ritualist Boss Group 3"),
    ((-22000, -9400), "Third Margonite Group 1"),
    ((-22800, -9800), "Third Margonite Group 2"),
    ((-23000, -10600), "Fourth Margonite Group 1"),
    ((-23150, -12250), "Fourth Margonite Group 2"),
    ((-22800, -13500), "Fifth Margonite Group 1"),
    ((-21300, -14000), "Fifth Margonite Group 2"),
    ((-22800, -13500), "Sixth Margonite Group 1"),
    ((-23000, -10600), "Sixth Margonite Group 2"),
    ((-21500, -9500), "Sixth Margonite Group 3"),
    ((-21000, -9500), "Seventh Margonite Group 1"),
    ((-19500, -8500), "Seventh Margonite Group 2"),
    ((-22000, -9400), "Temple Monolith Group 1"),
    ((-23000, -10600), "Temple Monolith Group 2"),
    ((-22800, -13500), "Temple Monolith Group 3"),
    ((-19500, -13100), "Temple Monolith Group 4"),
    ((-18000, -13100), "Temple Monolith Group 5"),
    ((-18000, -13100), "Margonite Boss Group"),
]
# How many groups there are before each stop on the way
BEFORE_MARGONITES = 5
BEFORE_BLESSING = 6
BEFORE_TOME = 20
BEFORE_BOSSES = 30

# The original waits without a limit for these
FIGHT_LIMIT = 5 * 60
REVIVE_LIMIT = 60
WURM_LIMIT = 10


def run(gw):
    gw.travel.leave_outpost(WAY_OUT, "THE_SULFUROUS_WASTES", resign=False)
    gw.info("Taking the Sunspear blessing against undead")
    gw.npc.talk((-660, 16000), dialogs=[0x83, 0x85])
    enter_wurm()

    kill_groups(0, BEFORE_MARGONITES)
    for point in [(-7500, 11925), (-9300, 12500), (-11000, 11250), (-13200, 9000)]:
        tunnel_to(point)
    kill_groups(BEFORE_MARGONITES, BEFORE_BLESSING)

    gw.info("Taking the Lightbringer blessing against Margonites")
    tunnel_to((-20600, 7270))
    gw.npc.talk((-20600, 7270), dialogs=[0x85])
    kill_groups(BEFORE_BLESSING, BEFORE_TOME)

    gw.info("Picking up the tome")
    tunnel_to((-21300, -14000))
    use_nearest_thing()
    kill_groups(BEFORE_TOME, BEFORE_BOSSES)

    gw.info("Calling the Margonite bosses")
    tunnel_to((-16000, -13100))
    tunnel_to((-18180, -13540))
    gw.sleep_about(1)
    use_nearest_thing()
    kill_groups(BEFORE_BOSSES, len(GROUPS))


def enter_wurm():
    gw.info("Entering the wurm")
    gw.move.run_to(WURM)
    gw.sleep_about(5)
    on_foot = skills()
    gw.items.use_object(WURM)
    # With the skills of the own build, the rest makes no sense
    gw.wait_until("the skills of the wurm", WURM_LIMIT, lambda: skills() != on_foot, alive=True)
    gw.sleep_about(1.5)


def skills():
    return [slot.skill for slot in gw.skills.skillbar()]


def use_nearest_thing():
    """Takes or uses what lies nearest to the player, as the key for the nearest item does, and puts it down again."""
    me = gw.agents.player()
    things = [agent for agent in gw.agents.all() if agent.kind in ("static", "item") and agent.distance_to(me) < EARSHOT]
    if not things:
        gw.warn("There is nothing to pick up here")
        return
    thing = min(things, key=me.distance_to)
    if thing.kind == "item":
        gw.items.pick_up(thing)
    else:
        gw.items.use_object(thing)
    gw.sleep_about(2)
    try:
        gw.items.drop_bundle()
    except gw.CommandLost:
        # It is not known how a player on a wurm looks who carries nothing
        gw.info("It cannot be seen whether it was put down")
    gw.sleep_about(1)


def kill_groups(first, end):
    for index in range(first, end):
        point, name = GROUPS[index]
        gw.step(index + 1, len(GROUPS), name)
        kill_group(point)


def kill_group(point):
    speed_team()
    foes = gw.agents.foes(GROUP_RANGE, around=point)
    if not foes:
        # Also if the group is still too far away to be seen. The heroes kill it then, and what it drops stays there
        walk(lambda: gw.move.run_to(point))
        gw.items.open_chests(SPIRIT)
        return
    target = min(foes, key=gw.agents.player().distance_to)
    walk(lambda: gw.move.approach(target))
    until = gw.now() + 3
    while gw.skills.is_recharged(SIEGE) and gw.now() < until and not is_dead():
        gw.skills.use_skill(SIEGE, target)
        gw.sleep_about(0.05)

    fight()
    living = living_heroes()
    if gw.agents.player().health < 0.75 or len(living) < 7:
        # Heals, and revives the others
        gw.skills.use_skill(WAIL)
    gw.sleep_about(1)
    if len(living_heroes()) < 2:
        raise gw.Error("nearly the whole party is dead")
    if is_dead():
        wait_for_revival()
    gw.items.pick_up_items()
    gw.items.open_chests(SPIRIT)


def fight():
    """While the player is dead, the heroes go on."""
    called = None
    until = gw.now() + FIGHT_LIMIT
    while True:
        check_party()
        if gw.now() > until:
            raise gw.Error("the fight takes too long")
        target = nearest_foe()
        if target is not None and not is_dead():
            if gw.skills.is_recharged(TUNNEL):
                gw.skills.use_skill(TUNNEL)
            if target.id != called:
                gw.agents.call_target(target)
                called = target.id
            gw.sleep_about(0.05)
            if gw.skills.skillbar()[SMASH - 1].adrenaline >= SMASH_ADRENALINE:
                gw.skills.use_skill(SMASH)
            attack()
        else:
            gw.sleep(0.5)
        if gw.agents.foes_in_range(SPELLCAST) == 0:
            return


def attack():
    target = nearest_foe()
    if target is None:
        return
    gw.agents.attack(target)
    gw.sleep(0.05)
    for skill in (BITE, STRIKE):
        if gw.skills.is_recharged(skill):
            gw.skills.use_skill(skill, target)
            gw.sleep(0.05)
            return
    gw.sleep_about(ATTACK_TIME)


def nearest_foe():
    return next(iter(gw.agents.foes()), None)


def speed_team():
    """All wurms dig, which makes them faster."""
    if gw.skills.is_recharged(TUNNEL) and not is_dead():
        gw.skills.use_skill(TUNNEL)
        for hero in living_heroes():
            gw.skills.start_hero_skill(hero.number, TUNNEL)


def tunnel_to(point):
    speed_team()
    walk(lambda: gw.move.run_to(point))


def walk(way):
    """The heroes can revive a player who has died on the way."""
    try:
        way()
    except gw.Error:
        if not is_dead():
            raise
        wait_for_revival()
        way()


def wait_for_revival():
    gw.info("The player died, waiting for the heroes")
    until = gw.now() + REVIVE_LIMIT
    while is_dead():
        check_party()
        if gw.now() > until:
            raise gw.Error("the player died and was not revived")
        gw.sleep(0.5)


def check_party():
    if gw.party.is_party_wiped():
        raise gw.Error("the player died, and no hero is left who can revive")


def living_heroes():
    living = []
    for hero in gw.party.heroes():
        agent = gw.agents.agent(hero.agent) if hero.agent is not None else None
        if agent is not None and not agent.is_dead:
            living.append(hero)
    return living


def is_dead():
    return gw.agents.player().is_dead
