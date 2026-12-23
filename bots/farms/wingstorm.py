"""Lets the heroes clear the way to Wingstorm in Drazach Thicket, and kills him alone, from behind spirits.

Ported from src/farms/Wingstorm.au3 of BotsHub, by GitHub Copilot, after Brightclaw.au3 by caustic-kronos, Copyright 2026,
Apache License 2.0. Changed: written in Python for Rust4GW, without the log for finding mistakes. It looks for loot where
Wingstorm fell: the original means to, but never notes the place.
"""

import math

import gw
from gw import SPELLCAST
from spirit_boss import Boss, follow_path, get_to, go_to, use_hex

# The last one is the exit
WAY_OUT = [(-4045, 13404), (-5113, 13949), (-6250, 14370), (-6400, 14500)]

WINGSTORM = 3714

# The skills of the build in the JSON file
PAINFUL_BOND = 1
SIGNET_OF_SPIRITS = 2
BLOODSONG = 3
VAMPIRISM = 4
PAIN = 5
SHADOWSONG = 6
SPIRIT_WALK = 7
SHADOW_SANCTUARY = 8
# Energy that it needs
PAINFUL_BOND_ENERGY = 15

FOR_SPIRITS = 3

WAIT_AT = (-7350, -12600)
PATH = [
    (-3904, -16110),
    (-5009, -15721),
    (-6248, -15549),
    (-7478, -15357),
    (-8317, -15082),
    (-8598, -14207),
    (-8429, -13705),
    (-7939, -13213),
    (-7538, -12820),
    WAIT_AT,
]
HERO_TURNS_AT = 6
# Between both groups, and near the entrance
HEROES_FIGHT_AT = (-5330, -10520)
HEROES_SAFE_AT = (-3904, -16110)
SPIRITS_AT = (-5634, -9844)
PULL_AT = (-5815, -9590)
BEHIND_SPIRITS = (-5560, -9960)
RETREAT = 2 * 650

CLEAR_LIMIT = 95
CLEAR_AT_LEAST = 12
BOSS_LIMIT = 15
OPENING_LIMIT = 12
FIGHT_LIMIT = 90


def run(gw):
    gw.travel.leave_outpost(WAY_OUT, "DRAZACH_THICKET")
    gw.step(1, 5, "Running there")
    gw.party.change_weapon_set(FOR_SPIRITS)
    gw.party.call_all_back()
    follow_path(PATH, 360, HERO_TURNS_AT, lambda: None)
    gw.step(2, 5, "The heroes clear the way")
    send_heroes(HEROES_FIGHT_AT)
    wait_for_heroes()
    send_heroes(HEROES_SAFE_AT)
    boss = Boss(WINGSTORM)
    gw.step(3, 5, "Calling spirits")
    own_spirits = call_spirits()
    gw.step(4, 5, "Killing Wingstorm")
    open_fight(boss)
    get_away(boss, own_spirits)
    fight(boss)
    gw.step(5, 5, "Picking up loot")
    boss.pick_up_loot()


def send_heroes(to):
    gw.party.call_all_back()
    gw.sleep_about(0.1)
    gw.party.flag_party(to)
    gw.sleep_about(0.3)


def wait_for_heroes():
    """Until no foe is near them for 4 seconds, or Wingstorm is the closest foe for 2 seconds."""
    start = gw.now()
    calm = seen = 0
    while gw.now() - start < CLEAR_LIMIT:
        gw.agents.check_alive()
        calm = 0 if are_heroes_near_foes() else calm + 1
        nearest = next(iter(gw.agents.foes(2200)), None)
        seen = seen + 1 if nearest is not None and nearest.model == WINGSTORM else 0
        if gw.now() - start >= CLEAR_AT_LEAST and (seen >= 4 or calm >= 8):
            return
        gw.sleep(0.5)
    raise gw.Error("the heroes did not clear the way in time")


def are_heroes_near_foes():
    heroes = [gw.agents.agent(hero.agent) for hero in gw.party.heroes() if hero.agent is not None]
    return any(gw.agents.foes_in_range(1400, hero) > 0 for hero in heroes if hero is not None and not hero.is_dead)


def spirits():
    return [agent for agent in gw.agents.all() if agent.allegiance == "spirit" and not agent.is_dead]


def call_spirits():
    """Gives the IDs of the own ones. Heroes can have left others there."""
    go_to(SPIRITS_AT, 260, 12)
    others = {spirit.id for spirit in spirits()}
    for skill in (BLOODSONG, VAMPIRISM, PAIN, SIGNET_OF_SPIRITS, SHADOWSONG):
        gw.agents.check_alive()
        gw.skills.use_skill(skill)
    return {spirit.id for spirit in spirits()} - others


def open_fight(boss):
    go_to(PULL_AT, 260, 6)
    until = gw.now() + BOSS_LIMIT
    while not is_within(boss.look(), SPELLCAST + 120):
        gw.agents.check_alive()
        if gw.now() > until:
            raise gw.Error("Wingstorm is not there")
        gw.sleep(0.15)

    until = gw.now() + OPENING_LIMIT
    while gw.now() < until:
        gw.agents.check_alive()
        target = boss.look()
        if target is not None:
            # The player goes closer by itself if it has to
            gw.agents.attack(target)
            if use_hex(PAINFUL_BOND, target, PAINFUL_BOND_ENERGY):
                return
        gw.sleep(0.12)
    raise gw.Error("Painful Bond did not work on Wingstorm")


def is_within(agent, distance):
    return agent is not None and gw.agents.player().distance_to(agent) <= distance


# Getting away


def get_away(boss, own_spirits):
    spirit = find_spirit_behind(boss, own_spirits)
    if spirit is not None:
        walk_to_spirit(spirit)
    if gw.skills.is_recharged(SHADOW_SANCTUARY):
        gw.skills.use_skill(SHADOW_SANCTUARY)
        gw.sleep(0.25)
    gw.agents.check_alive()
    ahead = direction_from(boss.last_at)
    if ahead is not None:
        x, y = gw.agents.player().position
        if get_to((x + ahead[0] * RETREAT, y + ahead[1] * RETREAT), 220, 6):
            return
    get_to(BEHIND_SPIRITS, 260, 6)


def direction_from(point):
    """Away from a point, 1 long. None if the player stands on it."""
    x, y = gw.agents.player().position
    away_x, away_y = x - point.x, y - point.y
    length = math.hypot(away_x, away_y)
    return None if length == 0 else (away_x / length, away_y / length)


def find_spirit_behind(boss, own_spirits):
    """The one furthest behind the player, seen from Wingstorm. Those of others only if there are no own ones."""
    ahead = direction_from(boss.last_at)
    if ahead is None:
        return None
    me = gw.agents.player()

    def score(spirit):
        behind = (spirit.position.x - me.position.x) * ahead[0] + (spirit.position.y - me.position.y) * ahead[1]
        return (spirit.id in own_spirits, behind)

    near = [spirit for spirit in spirits() if me.distance_to(spirit) <= SPELLCAST + 220]
    return max(near, key=score, default=None)


def walk_to_spirit(spirit):
    for _ in range(3):
        gw.agents.check_alive()
        if gw.skills.is_recharged(SPIRIT_WALK):
            before = gw.agents.player().position
            gw.agents.change_target(spirit)
            gw.sleep(0.09)
            gw.skills.use_skill(SPIRIT_WALK, spirit)
            gw.sleep(0.26)
            if gw.agents.player().distance_to(before) >= 80:
                return
        gw.sleep(0.12)


# The fight


def fight(boss):
    """The spirits fight. The player stays behind them."""
    start = seen_at = hexed_at = gw.now()
    sanctuary_at = gw.now()
    while not boss.is_dead():
        gw.agents.check_alive()
        if gw.now() - start > FIGHT_LIMIT:
            raise gw.Error("Wingstorm still lives, but the time is over")
        target = boss.look()
        if target is None:
            if gw.now() - seen_at > 2.5:
                gw.warn("Wingstorm is gone, but was not seen dead")
                return
            gw.sleep(0.2)
            continue
        seen_at = gw.now()
        if gw.now() - hexed_at > 1.8:
            if is_within(target, SPELLCAST + 60):
                use_hex(PAINFUL_BOND, target, PAINFUL_BOND_ENERGY)
            hexed_at = gw.now()
        if gw.now() - sanctuary_at > 2 and gw.skills.is_recharged(SHADOW_SANCTUARY):
            gw.skills.use_skill(SHADOW_SANCTUARY)
            sanctuary_at = gw.now()
        gw.sleep(0.3)
    gw.agents.check_alive()
