"""Ministerial Commendations with an assassin, whose own skills heal, and with fewer orders for the heroes.

Ported from src/missions/MinisterialCommendationsSin.au3 of BotsHub, by caustic-kronos, with Gahais, Copyright 2025
caustic-kronos, Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import COMPASS, NEARBY, SPELLCAST, SPIRIT

from ministerial_commendations import (
    AWAY_FROM_LOOT,
    BALL_LIMIT,
    COMMON,
    FIRST_FOES_LIMIT,
    FIRST_GROUP_LIMIT,
    FIRST_PURITY_LIMIT,
    FULL_ADRENALINE,
    IMPORTANT,
    LEFTOVERS_LIMIT,
    LOOT_PASSES,
    NOT_MIKU,
    PODIUM,
    POINT_LIMIT,
    START,
    adrenaline,
    attack_or_use,
    check_mission,
    enter_mission,
    get_adrenaline,
    has_last_foe_come,
    health,
    miku_or_player,
    run_to_kill_spot,
    strike,
    take_positions,
    use,
    wait_at_first_stairs,
)

# The skills of the build in the JSON file
GREAT_DWARF_ARMOR = 1
TO_THE_LIMIT = 2
HUNDRED_BLADES = 3
WHIRLWIND_ATTACK = 4
HEALING_SIGNET = 5
SHADOW_REFUGE = 6
SOLDIERS_SPEED = 7
EBON_BATTLE_STANDARD_OF_HONOR = 8

# The heroes that get orders, and the places of their skills
WARDS, PROTECTION = 4, 7
WARD_AGAINST_MELEE = 7
SOUL_TWISTING = 1
SHELTER = 2
UNION = 3
DISPLACEMENT = 4
ARMOR_OF_UNFEELING = 5

PULL_POINT = (-6150, -5150)
PULL_LIMIT = 7
# Miku gets help for this long before the player goes on
MIKU_LIMIT = 9
# For the Ministry of Purity to come to the stairs
STAIRS_PAUSE = 20
SPIKE_LIMIT = 22
# Points of health. Below it, the player strikes at once
EMERGENCY = 400
# The green items are of no use
LEAVE = ["green"]


def run(gw):
    enter_mission()
    gw.step(1, 6, "Preparing to fight")
    prepare()
    gw.step(2, 6, "Fighting the first group")
    fight_first_group()
    gw.step(3, 6, "Running to the stairs")
    run_to_kill_spot(speed_up)
    gw.sleep(STAIRS_PAUSE)
    # Against the traps of the rangers
    use(GREAT_DWARF_ARMOR)
    gw.sleep_about(0.5)
    gw.step(4, 6, "Waiting for the Ministry of Purity")
    is_emergency = wait_for_ball()
    gw.step(5, 6, "Killing the Ministry of Purity")
    kill(is_emergency)
    gw.sleep_about(1)
    gw.step(6, 6, "Picking up loot")
    # Several times: what belongs to a hero is free for all after a while
    for _ in range(LOOT_PASSES):
        check()
        gw.items.pick_up_items(SPIRIT, while_walking=lambda: heal(0.9, 0.8), leave=LEAVE)
        gw.sleep_about(3)


def check():
    check_mission()
    gw.agents.check_alive()


def heal(refuge_below, signet_below):
    """The signet only if the player still needs it after Shadow Refuge."""
    if health() < refuge_below:
        use(SHADOW_REFUGE)
        if health() < signet_below:
            use(HEALING_SIGNET)


def speed_up():
    use(SOLDIERS_SPEED)


def prepare():
    """The foes become hostile at a fixed time, so the pauses matter."""
    take_positions()
    gw.sleep(11)
    check()
    order = gw.skills.start_hero_skill
    for skill in (SOUL_TWISTING, SHELTER, UNION):
        order(PROTECTION, skill)
        gw.sleep_about(2)
    order(PROTECTION, DISPLACEMENT)
    gw.sleep(10)
    check()
    order(PROTECTION, ARMOR_OF_UNFEELING)
    gw.sleep_about(2)
    order(WARDS, WARD_AGAINST_MELEE)
    gw.sleep_about(4.5)
    gw.skills.use_skill(EBON_BATTLE_STANDARD_OF_HONOR)
    gw.sleep_about(1)


def fight_first_group():
    start = gw.now()
    gw.sleep_about(1)
    foes = wait_for_foes(start + FIRST_FOES_LIMIT, 1) or pull()
    while foes > 1 and gw.now() - start < FIRST_GROUP_LIMIT:
        check_mission()
        if gw.agents.player().is_dead:
            if gw.party.is_party_wiped():
                break
            # The heroes can revive
            gw.sleep_about(0.5)
            continue
        if miku_or_player().health < 0.6 or health() < 0.45:
            use(SHADOW_REFUGE)
            if health() < 0.7:
                use(HEALING_SIGNET)
            gw.sleep_about(0.35)
        use(HUNDRED_BLADES)
        use(TO_THE_LIMIT)
        attack_or_use(HUNDRED_BLADES)
        foes = gw.agents.foes_in_range(COMPASS)
    gw.agents.check_alive()
    if foes > 1:
        gw.info("Most of them should be dead by now, but the time is over")

    gw.items.pick_up_items(leave=COMMON + LEAVE, also=IMPORTANT)
    gw.party.call_all_back()
    until = gw.now() + MIKU_LIMIT
    while gw.agents.foes_in_range(SPELLCAST, NOT_MIKU) > 2 and gw.now() < until:
        check()
        heal(0.85, 0.7)
        attack_or_use(HUNDRED_BLADES, pause=1.2)
        gw.sleep_about(0.25)
    # The heroes kill the last ones
    gw.party.flag_party(PODIUM)
    speed_up()
    wait_at_first_stairs()
    gw.party.flag_party(AWAY_FROM_LOOT)
    gw.sleep_about(0.25)


def wait_for_foes(until, pause):
    """How many there are."""
    while not (foes := gw.agents.foes_in_range(COMPASS)) and gw.now() < until:
        gw.sleep_about(pause)
        check()
    return foes


def pull():
    gw.info("No foes have come. Going a bit towards them")
    heal(0.85, 0.75)
    speed_up()
    for point in (PULL_POINT, START):
        gw.move.run_to(point, timeout=POINT_LIMIT)
        gw.sleep_about(0.5)
    foes = wait_for_foes(gw.now() + PULL_LIMIT, 0.75)
    if not foes:
        raise gw.Error("the first group did not come")
    return foes


def wait_for_ball():
    """Until they stand together. Whether the player cannot wait any longer."""
    start = gw.now()
    while not (foes := gw.agents.foes_in_range(SPELLCAST)) and gw.now() - start < FIRST_PURITY_LIMIT:
        gw.sleep_about(1)
        check()
    if not foes:
        raise gw.Error("the Ministry of Purity did not come")

    came = gw.now()
    while not (has_last_foe_come() and adrenaline(WHIRLWIND_ATTACK) >= FULL_ADRENALINE):
        check()
        points = gw.agents.player().health_points
        # They are not known before the first hit
        if points is not None and points < EMERGENCY:
            gw.info(f"Striking at once, with {points:.0f} points of health")
            return True
        if gw.now() - came >= SPIKE_LIMIT or gw.now() - start >= BALL_LIMIT:
            gw.info("Not all of them stand together, but the time is over")
            break
        if foes > 3:
            get_adrenaline(TO_THE_LIMIT, WHIRLWIND_ATTACK)
        heal(0.9, 0.82)
        foes = gw.agents.foes_in_range(NEARBY)
        gw.sleep_about(0.1)
    gw.agents.check_alive()
    return False


def kill(is_emergency):
    heal(0.9, 0.65)
    if not is_emergency:
        # They come closer still
        until = gw.now() + 2
        while gw.now() < until:
            check()
            if health() < 0.9:
                use(SHADOW_REFUGE)
            gw.sleep_about(0.1)
        if health() < 0.65:
            use(HEALING_SIGNET)
    gw.agents.check_alive()
    use(EBON_BATTLE_STANDARD_OF_HONOR)
    gw.agents.check_alive()
    use(HUNDRED_BLADES)

    before = gw.agents.foes_in_range(NEARBY)
    strike(WHIRLWIND_ATTACK, lambda: get_adrenaline(TO_THE_LIMIT, WHIRLWIND_ATTACK))
    until = gw.now() + LEFTOVERS_LIMIT
    while (foes := gw.agents.foes(NEARBY)) and gw.now() < until:
        check()
        get_adrenaline(TO_THE_LIMIT, WHIRLWIND_ATTACK)
        # As in the original, which does not attack while it needs healing
        if health() < 0.9:
            heal(0.9, 0.6)
            gw.sleep_about(0.1)
        elif adrenaline(WHIRLWIND_ATTACK) >= FULL_ADRENALINE:
            use(WHIRLWIND_ATTACK, foes[0])
            gw.sleep_about(0.2)
        else:
            attack_or_use()
    gw.move.cancel()
    gw.agents.check_alive()
    gw.info(f"{gw.agents.foes_in_range(NEARBY)} of {before} foes are left")
    gw.sleep(0.25)
