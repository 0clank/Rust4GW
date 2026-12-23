"""Plays the mission Auspicious Beginnings as Keiran Thackeray, together with Miku.

Ported from src/missions/WarSupplyKeiran.au3 of BotsHub, by Danylia, RiflemanX, Zaishen Silver and Gahais, Copyright 2025
caustic-kronos, Apache License 2.0. Changed: written in Python for Rust4GW.
"""

from math import atan2

import gw
from gw import AREA, EARSHOT, LONGBOW, NEARBY, SPIRIT

MISSION = "AUSPICIOUS_BEGINNINGS"
HALL = "HALL_OF_MONUMENTS"
WAY_TO_HALL = [(-3477, 4245), (-4060, 4675), (-4448, 4952), (-4779, 5209)]
GWEN = (-6583, 6672)
GIVE_BOW = 0x8A
POOL_SIDE = (-6445, 6415)
POOL = (-6662, 6584)
ENTER_MISSION = 0x64B
BOW_SET = 4
DAMAGE_SET = 3

# The skills of Keiran
SNIPER_SHOT = 1
GRAVESTONE_MARKER = 2
TERMINAL_VELOCITY = 3
RAIN_OF_ARROWS = 4
RELENTLESS_ASSAULT = 5
NATURES_BLESSING = 6

MIKU = 8433
# Her agent has always had this ID
MIKU_AGENT = 3
MIKU_FAR = 1650

# x, y, what is there, and for how many seconds to wait for foes: that gives Miku the time to come too
WAY = [
    (11900, -4800, "Group 1", 20),
    (10700, -5700, "Group 2", 5),
    (9600, -6700, "Moving", 1),
    (8700, -8000, "Group 3", 1),
    (8000, -8600, "Moving", 1),
    (6900, -8400, "Moving", 1),
    (5700, -8000, "Group 4", 15),
    (4600, -9230, "Moving", 0),
    (3750, -10000, "Moving", 0),
    (3070, -11300, "Avoiding group 5", 0),
    (2250, -12300, "Moving", 0),
    (1100, -13200, "Avoiding group 6", 0),
    (-200, -12800, "Moving", 0),
    (-1000, -12250, "Moving", 0),
    (-2000, -11600, "Group 7", 2),
    (-4250, -12400, "Moving", 2),
    (-5150, -12800, "Moving", 0),
    (-6900, -12100, "Moving", 2),
    (-6900, -10500, "Group 8", 2),
    (-8200, -9850, "Moving", 2),
    (-8700, -9100, "Moving", 2),
    (-10100, -8400, "Group 9", 2),
    (-13400, -8000, "Moving", 2),
    (-16775, -9000, "Waiting for the last group", 20),
    (-16000, -8500, "Last group", 0),
]

FIGHT_LIMIT = 180
WALK_LIMIT = 180

# Meteor Shower, Fire Storm, Ray of Judgment, Unsteady Ground, Sandstorm, Savannah Heat: interrupt them, and leave the place
AREA_SKILLS = {192, 197, 830, 1083, 1372, 1380}
# Healing Signet, Resurrection Signet, Empathy, Animate Bone Minions, Vengeance, Troll Unguent, Flesh of My Flesh, Animate Flesh
# Golem, Resurrection Chant, Renew Life, Signet of Return: interrupt them
OTHER_SKILLS = {1, 2, 26, 85, 315, 446, 791, 832, 1128, 1263, 1778}

# Which foes die first, by model. Utils-Agents.au3: CreateMobsPriorityMap
FIRST = [
    range(8251, 8259),  # Savants and Adherents
    range(8259, 8263),  # Priests
    [*range(8243, 8247), *range(8287, 8294)],  # Ritualists
    range(8263, 8266),  # Abbots
    range(8237, 8243),  # Sycophants
    range(8247, 8251),  # Fanatics
]


def run(gw):
    bring_bow()
    gw.move.run_to(POOL_SIDE)
    gw.npc.talk(POOL, dialogs=[ENTER_MISSION])
    gw.map.wait_for_map(MISSION, timeout=22)
    gw.sleep_about(1)

    gw.info("Waiting for the first dialogs to end")
    gw.move.run_to((11500, -5050))
    gw.sleep(20)
    gw.agents.check_alive()
    gw.party.change_weapon_set(DAMAGE_SET)
    gw.sleep(0.2)

    for number, (x, y, name, wait) in enumerate(WAY, start=1):
        gw.step(number, len(WAY), name)
        try:
            go_to((x, y), wait)
        except gw.NotLoaded:
            # The mission ends by itself some time after the last group is dead. That can come while the player still waits for
            # it, at the point before the last one
            if number < len(WAY) - 1:
                raise gw.Error("the mission ended before the last group was reached") from None
    gw.wait_until("the end of the mission", 120, lambda: gw.map.is_on(HALL), interval=1, alive=True)


def bring_bow():
    """Goes into the Hall of Monuments with Keiran's Bow in the hands, without which the mission does not open."""
    has_bow = gw.items.equip("KEIRANS_BOW", BOW_SET)
    gw.travel.leave_outpost(WAY_TO_HALL, HALL, resign=False)
    gw.sleep_about(1)
    if not has_bow:
        gw.info("Getting Keiran's Bow from Gwen")
        gw.npc.talk(GWEN, dialogs=[GIVE_BOW])
        gw.wait_until("Keiran's Bow", 10, lambda: gw.items.equip("KEIRANS_BOW", BOW_SET), interval=0.5)


def check_mission():
    gw.agents.check_alive()
    if not gw.map.is_on(MISSION):
        raise gw.NotLoaded("the mission is over")


def go_to(point, wait):
    walk(point)
    for _ in range(wait):
        if gw.agents.foes(EARSHOT):
            break
        gw.sleep(1)
    check_mission()

    # Before it goes on, both have to be well and together
    while True:
        miku = find_miku()
        if miku is None:
            return
        is_far = gw.agents.player().distance_to(miku) > MIKU_FAR
        if not (is_far or needs_healing(miku) or miku.is_dead):
            return
        heal(miku)
        if is_far:
            walk(miku)
        gw.sleep(1)
        check_mission()


def walk(point):
    """Kills all on the way, and opens chests. Goes on after the time limit, as the original."""
    until = gw.now() + WALK_LIMIT
    for _ in range(3):
        has_arrived = gw.move.run_to(point, precision=NEARBY, while_running=fight, timeout=WALK_LIMIT)
        gw.items.open_chests(SPIRIT, while_walking=fight)
        check_mission()
        if has_arrived or gw.now() > until:
            return
    raise gw.Error("something is in the way")


def find_miku():
    for agent in gw.agents.all():
        if agent.model == MIKU:
            return agent
    return gw.agents.agent(MIKU_AGENT)


def needs_healing(miku):
    return gw.agents.player().health < 0.75 or (miku is not None and miku.health < 0.75)


def heal(miku):
    if needs_healing(miku) and gw.skills.is_recharged(NATURES_BLESSING):
        gw.skills.use_skill(NATURES_BLESSING)


def fight():
    """Kills the foes in range one after the other, the most dangerous first."""
    if not gw.agents.foes(LONGBOW):
        return
    until = gw.now() + FIGHT_LIMIT
    while (foes := gw.agents.foes(LONGBOW)) and gw.now() < until:
        kill(min(foes, key=danger), until)
        check_mission()
    gw.sleep_about(0.5)
    gw.items.pick_up_items(LONGBOW)


def danger(foe):
    return next((place for place, models in enumerate(FIRST) if foe.model in models), len(FIRST))


def is_target(agent):
    return agent is not None and agent.allegiance == "foe" and not agent.is_dead and agent.health > 0


def kill(target, until):
    gw.agents.change_target(target)
    gw.sleep(0.1)
    gw.move.approach(target)
    gw.agents.attack(target)
    gw.sleep(0.1)
    # The original goes on until the target is dead, however long that takes
    while is_target(target) and gw.now() < until:
        check_mission()
        miku = find_miku()
        heal(miku)
        gw.agents.attack(target)
        gw.sleep(0.05)
        use_next_skill(target, miku)
        # Things in between can stop the arrows
        if gw.agents.player().distance_to(target) > AREA:
            gw.move.start(target)
        gw.sleep(0.5)
        target = gw.agents.target()


def use_next_skill(target, miku):
    foes = gw.agents.foes(LONGBOW)
    hexed = casting = None
    for foe in foes:
        if foe.is_hexed:
            hexed = foe
            break
        if foe.is_casting and foe.skill in AREA_SKILLS | OTHER_SKILLS:
            casting = foe
            break

    me = gw.agents.player()
    is_recharged = gw.skills.is_recharged
    if me.is_knocked_down:
        gw.sleep(0.5)
    elif miku is not None and stands_idle(miku, me, foes):
        go_behind(miku, me)
    elif hexed is not None and is_recharged(SNIPER_SHOT):
        gw.skills.use_skill(SNIPER_SHOT, hexed)
        gw.sleep_about(0.1)
    elif casting is not None and is_recharged(TERMINAL_VELOCITY):
        gw.skills.use_skill(TERMINAL_VELOCITY, casting)
        if casting.skill in AREA_SKILLS:
            evade(casting)
    elif me.has_condition and is_recharged(RELENTLESS_ASSAULT):
        gw.skills.use_skill(RELENTLESS_ASSAULT, target)
        gw.sleep_about(0.1)
    elif is_recharged(RAIN_OF_ARROWS):
        gw.skills.use_skill(RAIN_OF_ARROWS, target)
    elif is_recharged(GRAVESTONE_MARKER):
        gw.skills.use_skill(GRAVESTONE_MARKER, target)
        gw.sleep_about(0.1)
    elif is_recharged(TERMINAL_VELOCITY):
        gw.skills.use_skill(TERMINAL_VELOCITY, target)


def stands_idle(miku, me, foes):
    """The foes are too far away for her, but not for the player."""
    return (
        me.is_fighting
        and not miku.is_fighting
        and not miku.is_dead
        and any(foe.is_fighting for foe in foes)
        and all(foe.distance_to(miku) >= EARSHOT for foe in foes)
    )


def go_behind(miku, me):
    (x, y), (from_x, from_y) = miku.position, me.position
    angle = atan2(y - from_y, x - from_x)
    gw.move.run_to(miku.position.towards(angle, NEARBY), timeout=20)


def evade(foe):
    """In case the interrupt came too late. The original goes in any direction, this sideways of the foe."""
    me = gw.agents.player().position
    (x, y) = foe.position
    angle = atan2(me.y - y, me.x - x) + 1.57
    gw.move.run_to(me.towards(angle, 400), timeout=5)
