"""Draws Chkkr Brightclaw to a safe place in Melandru's Hope and kills him with spirits and hexes.

Ported from src/farms/Brightclaw.au3 of BotsHub, by caustic-kronos, with Gahais, Copyright 2025 caustic-kronos, Apache License
2.0. Changed: written in Python for Rust4GW, without the recorder and the log for finding mistakes. It resigns after each run,
which a switch for tests keeps the original from doing, and never takes another foe for Brightclaw.
"""

import gw
from gw import SPELLCAST
from spirit_boss import Boss, follow_path, go_to, use_hex

# The last one is the exit
WAY_OUT = [(-4069, -9535), (-6600, -10257), (-7200, -10600)]

BRIGHTCLAW = 2038

# The skills of the build in the JSON file
PAINFUL_BOND = 1
SIGNET_OF_SPIRITS = 2
BLOODSONG = 3
SHADOWSONG = 4
PAIN = 5
# The original calls it Armor of Unfeeling, but this is what its build has
VAMPIRISM = 6
DARK_ESCAPE = 7
PAIN_INVERTER = 8
# Energy that it needs
HEXES = [(PAINFUL_BOND, 15), (PAIN_INVERTER, 10)]

HERO = 1
HERO_BACK = (14051, 20994)

FOR_SPIRITS = 3
BOW = 4

PATH = [
    (14624, 20973),
    (14051, 20994),
    (13486, 20933),
    (12926, 20768),
    (12481, 20405),
    (12088, 19977),
    (11694, 19547),
    (11310, 19110),
    (10925, 18670),
    (10488, 18290),
    (9943, 18114),
    (9360, 18123),
    (8781, 18177),
    (8205, 18264),
    (7636, 18392),
    (7070, 18518),
    (6492, 18477),
    (5923, 18349),
    (5356, 18217),
    (4774, 18223),
    (4202, 18332),
    (3699, 18600),
]
HERO_TURNS_AT = 10
PULL_AT = (3700, 18583)
NEST = (3115, 18499)

APPROACH_LIMIT = 8
HEX_LIMIT = 10
ENGAGE_LIMIT = 25
FIGHT_LIMIT = 90


def run(gw):
    gw.travel.leave_outpost(WAY_OUT, "MELANDRUS_HOPE")
    boss = Boss(BRIGHTCLAW)
    gw.step(1, 4, "Running to Brightclaw")
    gw.party.change_weapon_set(FOR_SPIRITS)
    follow_path(PATH, 350, HERO_TURNS_AT, lambda: gw.party.flag_hero(HERO, HERO_BACK))
    gw.step(2, 4, "Pulling him")
    pull(boss)
    gw.step(3, 4, "Killing him")
    kill(boss)
    gw.step(4, 4, "Picking up loot")
    if gw.skills.is_recharged(DARK_ESCAPE):
        gw.skills.use_skill(DARK_ESCAPE)
    gw.sleep_about(0.05)
    gw.party.change_weapon_set(BOW)
    boss.pick_up_loot()


def pull(boss):
    gw.party.change_weapon_set(BOW)
    go_to(PULL_AT, 260, 7)
    target = find(boss)
    # He may have come by himself
    if not target.is_fighting:
        gw.sleep_about(0.25)
        gw.agents.attack(target)
        gw.sleep_about(2.5)
    go_to(NEST, 250, 12)
    gw.sleep_about(0.7)


def find(boss):
    """Small steps help to see him if he is just out of sight."""
    for attempt in range(1, 5):
        target = boss.look()
        if target is not None:
            return target
        gw.move.run_to((PULL_AT[0] + 50 * attempt, PULL_AT[1] - 30 * attempt), 25, timeout=2)
        gw.sleep(0.2)
    # The original attacks any other foe then
    raise gw.Error("Brightclaw is not there")


def kill(boss):
    gw.party.change_weapon_set(FOR_SPIRITS)
    gw.sleep_about(0.8)
    until = gw.now() + APPROACH_LIMIT
    while gw.now() < until and not is_within(boss.look(), 1400):
        gw.agents.check_alive()
        gw.sleep(0.25)
    for skill in (SIGNET_OF_SPIRITS, BLOODSONG, SHADOWSONG, PAIN, VAMPIRISM):
        gw.agents.check_alive()
        gw.skills.use_skill(skill)

    start = gw.now()
    has_come = open_with_hexes(boss)
    has_stepped = has_come
    if has_come:
        step_aside()
    elif not boss.is_dead():
        gw.warn("The first hexes did not work")
    hexed_at = gw.now()
    while not boss.is_dead():
        gw.agents.check_alive()
        if gw.now() - start > FIGHT_LIMIT:
            raise gw.Error("Brightclaw still lives, but the time is over")
        target = boss.look()
        if target is None:
            near = gw.agents.foes(1500)
            if near:
                gw.agents.attack(near[0])
            gw.sleep(0.2)
            continue
        if is_within(target, 1200):
            has_come = True
            if gw.now() - hexed_at > 0.3:
                use_hexes(target)
                hexed_at = gw.now()
        elif not has_stepped:
            step_aside()
            has_stepped = True
        elif not has_come and gw.now() - start > ENGAGE_LIMIT:
            raise gw.Error("Brightclaw did not come")
        gw.agents.attack(target)
        gw.sleep(0.35)
    gw.agents.check_alive()


def is_within(agent, distance):
    return agent is not None and gw.agents.player().distance_to(agent) <= distance


def open_with_hexes(boss):
    """Both hexes as soon as he is close enough. False if that did not work in time."""
    until = gw.now() + HEX_LIMIT
    left = list(HEXES)
    while gw.now() < until and not boss.is_dead():
        gw.agents.check_alive()
        target = boss.look()
        if is_within(target, SPELLCAST + 100):
            gw.agents.attack(target)
            gw.sleep(0.08)
            left = [(skill, energy) for skill, energy in left if not use_hex(skill, target, energy)]
            if not left:
                return True
        gw.sleep(0.12)
    return False


def use_hexes(target):
    if is_within(target, SPELLCAST + 60):
        for skill, energy in HEXES:
            use_hex(skill, target, energy)


def step_aside():
    """A little to the left and back, but not up the stairs."""
    x, y = gw.agents.player().position
    gw.move.run_to((x - 45, y + 20), 20, timeout=5)
