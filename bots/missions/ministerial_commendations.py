"""Helps Miku against the first foes of A Chance Encounter, and then kills the Ministry of Purity at the stairs with a sword.

Ported from src/missions/MinisterialCommendations.au3 of BotsHub, by caustic-kronos and Gahais, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW. ministerial_commendations_sin.py uses parts of it.
"""

import gw
from gw import COMPASS, NEARBY, SPELLCAST

MISSION = "KAINENG_A_CHANCE_ENCOUNTER"
NPC = (2240, -1264)
BESIDE_NPC = (1474, -1197)
ENTER_MISSION = 0x84

# The skills of the build in the JSON file
CONVICTION = 1
GRENTHS_AURA = 2
I_AM_UNSTOPPABLE = 3
VITAL_BOON = 4
TO_THE_LIMIT = 5
EBON_BATTLE_STANDARD_OF_HONOR = 6
HUNDRED_BLADES = 7
WHIRLWIND_ATTACK = 8
# Full for Whirlwind Attack
FULL_ADRENALINE = 130

# The heroes, and the places of their skills
MESMER_1, MESMER_2, MESMER_3, INEPTITUDE, SPIRITS, PROTECTION, BLOOD = range(1, 8)
ENERGY_SURGE = 1
STAND_YOUR_GROUND = 6
MAKE_HASTE = 7
SIGNET_OF_SPIRITS = 1
SPLINTER_WEAPON = 2
ESSENCE_STRIKE = 3
MEND_BODY_AND_SOUL = 5
SPIRIT_LIGHT = 6
SOUL_TWISTING = 1
SHELTER = 2
UNION = 3
DISPLACEMENT = 4
ARMOR_OF_UNFEELING = 5
BLOOD_BOND = 2
SPIRIT_TRANSFER = 4
RECOVERY = 8
MYSTIC_HEALING = [(MESMER_2, 8), (SPIRITS, 8), (PROTECTION, 7)]

HERO_PLACES = {
    MESMER_1: (-6524, -5178),
    MESMER_2: (-6165, -5585),
    MESMER_3: (-6224, -5075),
    INEPTITUDE: (-6033, -5271),
    SPIRITS: (-6524, -5178),
    PROTECTION: (-5766, -5226),
    BLOOD: (-6170, -4792),
}
SPIRITS_AFTERWARDS = (-6515, -5510)
START = (-6285, -5343)
PODIUM = (-6699, -5645)
AWAY_FROM_LOOT = (-7075, -5685)
FIRST_STAIRS = (-4693, -3137)
WAY = [
    (-4199, -1475),
    (-4709, -609),
    (-3116, 650),
    (-2518, 631),
    (-2096, -1067),
    (-815, -1898),
    (-690, -3769),
]
KILL_SPOT = (-850, -3961)
# The foes come from here, so the one nearest to it is the last
CENTER_OF_KAINENG = (1817, -798)

# Her agent has always had this ID
MIKU_AGENT = 58
# The original counts the foes around the number of her agent instead of around her, which AutoIt reads as this point
NOT_MIKU = (0, 0)

FIRST_FOES_LIMIT = 10
FIRST_GROUP_LIMIT = 80
# The heroes have this long to revive the player
REVIVAL_LIMIT = 10
STAIRS_LIMIT = 45
FIRST_PURITY_LIMIT = 55
BALL_LIMIT = 75
LEFTOVERS_LIMIT = 10
# The original has no limit for these
POINT_LIMIT = 60
WHIRLWIND_LIMIT = 20

LOOT_PASSES = 8
# Of the first group only gold and green items, lockpicks and rare materials, as there is no time for more
COMMON = ["white", "gray", "blue", "purple", "red"]
IMPORTANT = [
    "LOCKPICK",
    "FUR_SQUARE",
    "BOLT_OF_LINEN",
    "BOLT_OF_DAMASK",
    "BOLT_OF_SILK",
    "GLOB_OF_ECTOPLASM",
    "STEEL_INGOT",
    "DELDRIMOR_STEEL_INGOT",
    "MONSTROUS_CLAW",
    "MONSTROUS_EYE",
    "MONSTROUS_FANG",
    "RUBY",
    "SAPPHIRE",
    "DIAMOND",
    "ONYX_GEMSTONE",
    "LUMP_OF_CHARCOAL",
    "OBSIDIAN_SHARD",
    "TEMPERED_GLASS_VIAL",
    "LEATHER_SQUARE",
    "ELONIAN_LEATHER_SQUARE",
    "VIAL_OF_INK",
    "ROLL_OF_PARCHMENT",
    "ROLL_OF_VELLUM",
    "SPIRITWOOD_PLANK",
    "AMBER_CHUNK",
    "JADEITE_SHARD",
]


def run(gw):
    enter_mission()
    gw.step(1, 6, "Preparing to fight")
    prepare()
    gw.step(2, 6, "Fighting the first group")
    fight_first_group()
    gw.step(3, 6, "Running to the stairs")
    run_to_kill_spot()
    gw.step(4, 6, "Waiting for the Ministry of Purity")
    wait_for_ball()
    gw.step(5, 6, "Killing the Ministry of Purity")
    kill()
    gw.sleep_about(1)
    gw.step(6, 6, "Picking up loot")
    # Several times: what belongs to a hero is free for all after a while
    for _ in range(LOOT_PASSES):
        check_mission()
        gw.agents.check_alive()
        gw.items.pick_up_items(while_walking=heal)
        gw.sleep_about(3)


def enter_mission():
    x, y = gw.agents.player().position
    if -1400 < x < -550 and -2000 < y < -1100:
        gw.move.run_to(BESIDE_NPC, timeout=POINT_LIMIT)
    gw.sleep_about(1)
    try:
        gw.npc.talk(NPC)
    except gw.Error:
        gw.move.run_to(BESIDE_NPC, timeout=POINT_LIMIT)
        gw.npc.talk(NPC)
    gw.npc.answer([ENTER_MISSION])
    try:
        gw.map.wait_for_map(MISSION)
    except gw.Timeout:
        raise gw.Error("the mission did not begin. Can this character enter A Chance Encounter?") from None


def check_mission():
    if not gw.map.is_on(MISSION):
        raise gw.Error("the mission is over too early. That can happen when Miku dies")


def prepare():
    """The foes become hostile at a fixed time, so the pauses matter."""
    take_positions()

    order = gw.skills.start_hero_skill
    order(SPIRITS, SIGNET_OF_SPIRITS)
    order(BLOOD, RECOVERY)
    gw.sleep_about(2.5)
    for skill in (SHELTER, UNION, DISPLACEMENT, SOUL_TWISTING):
        order(PROTECTION, skill)
        gw.sleep_about(2.5)
    order(SPIRITS, SPLINTER_WEAPON, gw.agents.player())
    # As in the original, which means hero 6: this is Mend Body and Soul
    order(SPIRITS, ARMOR_OF_UNFEELING)
    # Exactly, as a fifth more would be too late
    gw.sleep(11)
    for hero in (MESMER_1, MESMER_2, MESMER_3):
        order(hero, ENERGY_SURGE)
    order(SPIRITS, ESSENCE_STRIKE)
    order(BLOOD, BLOOD_BOND)
    gw.sleep_about(2.5)
    # Now they are hostile
    order(INEPTITUDE, STAND_YOUR_GROUND)
    gw.skills.use_skill(EBON_BATTLE_STANDARD_OF_HONOR)
    gw.sleep_about(1)


def take_positions():
    for hero, place in HERO_PLACES.items():
        gw.party.flag_hero(hero, place)
    gw.move.run_to(START, timeout=POINT_LIMIT)
    gw.sleep_about(1)
    gw.party.flag_hero(SPIRITS, SPIRITS_AFTERWARDS)
    gw.sleep_about(1.5)


def fight_first_group():
    start = gw.now()
    gw.sleep_about(1)
    while not (foes := gw.agents.foes_in_range(COMPASS)) and gw.now() - start < FIRST_FOES_LIMIT:
        gw.sleep_about(1)
        check_mission()
        gw.agents.check_alive()
    if not foes:
        gw.warn("No foes have come")

    died = None
    while foes > 1 and gw.now() - start < FIRST_GROUP_LIMIT:
        check_mission()
        if gw.agents.player().is_dead:
            died = died or gw.now()
            if gw.now() - died > REVIVAL_LIMIT:
                break
            gw.sleep(0.25)
            continue
        died = None
        help_miku_and_player()
        attack_or_use(I_AM_UNSTOPPABLE, HUNDRED_BLADES, TO_THE_LIMIT)
        foes = gw.agents.foes_in_range(COMPASS)
    gw.agents.check_alive()
    if foes > 1:
        gw.info("Most of them should be dead by now, but the time is over")

    gw.items.pick_up_items(leave=COMMON, also=IMPORTANT)
    gw.party.call_all_back()
    gw.skills.start_hero_skill(INEPTITUDE, MAKE_HASTE, gw.agents.player())
    # The heroes kill the last ones
    gw.party.flag_party(PODIUM)
    gw.skills.use_skill(I_AM_UNSTOPPABLE)
    wait_at_first_stairs()

    target = miku_or_player()
    gw.skills.start_hero_skill(SPIRITS, MEND_BODY_AND_SOUL, target)
    gw.skills.start_hero_skill(BLOOD, MEND_BODY_AND_SOUL, target)
    gw.party.flag_party(AWAY_FROM_LOOT)


def wait_at_first_stairs():
    gw.move.start(FIRST_STAIRS)
    until = gw.now() + STAIRS_LIMIT
    while gw.agents.foes_in_range(SPELLCAST, NOT_MIKU) and gw.now() < until:
        check_mission()
        gw.agents.check_alive()
        gw.move.start(FIRST_STAIRS)
        gw.sleep_about(0.75)
    gw.sleep_about(0.5)
    check_mission()
    gw.agents.check_alive()


def miku_or_player():
    return gw.agents.agent(MIKU_AGENT) or gw.agents.player()


def help_miku_and_player():
    miku, me = miku_or_player(), gw.agents.player()
    target = miku if miku.health < 0.5 else me if me.health < 0.4 else None
    if target is not None:
        order_if_ready(SPIRITS, SPIRIT_LIGHT, target)
        order_if_ready(BLOOD, SPIRIT_TRANSFER, target)


def order_if_ready(hero, skill, target=None):
    # The original tells them again and again, also while it recharges
    if gw.skills.is_recharged(skill, hero):
        gw.skills.start_hero_skill(hero, skill, target)


def attack_or_use(*skills, pause=1.3):
    """Attacks the nearest foe and uses the first of these skills that is ready."""
    foes = gw.agents.foes(COMPASS)
    if not foes:
        gw.sleep(0.05)
        return
    gw.agents.attack(foes[0])
    gw.sleep(0.05)
    for skill in skills:
        if gw.skills.is_recharged(skill):
            use(skill, foes[0])
            return
    gw.sleep_about(pause)


def run_to_kill_spot(speed_up=lambda: None):
    for point in WAY:
        speed_up()
        gw.move.run_to(point, timeout=POINT_LIMIT)
        check_mission()
    speed_up()
    # As close as possible
    gw.move.run_to(KILL_SPOT, precision=2, timeout=POINT_LIMIT)
    check_mission()
    if gw.agents.player().distance_to(KILL_SPOT) > NEARBY:
        raise gw.Error("something is in the way to the stairs")
    gw.sleep_about(0.5)


def wait_for_ball():
    start = gw.now()
    while not (foes := gw.agents.foes_in_range(SPELLCAST)) and gw.now() - start < FIRST_PURITY_LIMIT:
        gw.sleep_about(1)
        check_mission()
        gw.agents.check_alive()

    while gw.now() - start < BALL_LIMIT and not (has_last_foe_come() and adrenaline() >= FULL_ADRENALINE):
        check_mission()
        gw.agents.check_alive()
        if foes > 3:
            get_adrenaline()
        if health() < 0.9:
            use(I_AM_UNSTOPPABLE)
        if gw.skills.is_recharged(CONVICTION) and not gw.skills.has_effect("CONVICTION"):
            use(CONVICTION, pause=0.1)
            use(VITAL_BOON)
        renew_vital_boon()
        if health() < 0.45:
            gw.skills.force_skill(GRENTHS_AURA)
        call_for_healing()
        foes = gw.agents.foes_in_range(NEARBY)
        gw.sleep_about(0.25)
    gw.agents.check_alive()
    if not gw.agents.foes(SPELLCAST):
        raise gw.Error("the Ministry of Purity did not come")
    if gw.now() - start >= BALL_LIMIT:
        gw.info("Not all of them stand together, but the time is over")


def has_last_foe_come():
    foes = gw.agents.foes(around=CENTER_OF_KAINENG)
    return bool(foes) and gw.agents.player().distance_to(foes[0]) <= NEARBY


def kill():
    if health() < 0.6:
        gw.skills.force_skill(GRENTHS_AURA)
    use(EBON_BATTLE_STANDARD_OF_HONOR)
    call_for_healing()
    use(HUNDRED_BLADES)
    gw.skills.force_skill(GRENTHS_AURA)

    before = gw.agents.foes_in_range(NEARBY)
    strike(WHIRLWIND_ATTACK, lambda: (call_for_healing(), get_adrenaline()))

    until = gw.now() + LEFTOVERS_LIMIT
    while (foes := gw.agents.foes(NEARBY)) and gw.now() < until:
        check_mission()
        gw.agents.check_alive()
        call_for_healing()
        get_adrenaline()
        if renew_vital_boon():
            gw.sleep_about(1)
        elif adrenaline() >= FULL_ADRENALINE:
            use(WHIRLWIND_ATTACK, foes[0])
            gw.sleep_about(0.2)
        else:
            attack_or_use(CONVICTION)
    gw.move.cancel()
    gw.agents.check_alive()
    gw.info(f"{gw.agents.foes_in_range(NEARBY)} of {before} foes are left")
    gw.sleep(0.25)


def strike(whirlwind, get_ready):
    full = adrenaline(whirlwind)
    until = gw.now() + WHIRLWIND_LIMIT
    # Until the adrenaline is gone: only that shows that it was used
    while gw.skills.is_recharged(whirlwind) and adrenaline(whirlwind) >= full and gw.now() < until:
        foes = gw.agents.foes(COMPASS)
        if not foes:
            break
        check_mission()
        gw.agents.check_alive()
        gw.sleep_about(0.2)
        get_ready()
        use(whirlwind, foes[0])
    gw.move.cancel()
    gw.sleep_about(0.25)
    gw.move.cancel()


def heal():
    if health() >= 0.9:
        return
    if gw.skills.is_recharged(CONVICTION) and not gw.skills.has_effect("CONVICTION"):
        use(CONVICTION)
    renew_vital_boon()
    for hero, skill in MYSTIC_HEALING:
        order_if_ready(hero, skill)


def call_for_healing():
    """Mystic Healing reaches the player from far away."""
    if health() < 0.7:
        for hero, skill in MYSTIC_HEALING:
            order_if_ready(hero, skill)


def renew_vital_boon():
    if health() < 0.6 and not gw.skills.has_effect("VITAL_BOON"):
        return use(VITAL_BOON)
    return False


def get_adrenaline(to_the_limit=TO_THE_LIMIT, whirlwind=WHIRLWIND_ATTACK):
    if adrenaline(whirlwind) < FULL_ADRENALINE:
        use(to_the_limit)


def adrenaline(whirlwind=WHIRLWIND_ATTACK):
    return gw.skills.skillbar()[whirlwind - 1].adrenaline


def health():
    return gw.agents.player().health


def use(skill, target=None, pause=0.05):
    """Whether it was used. Without a pause if it was not ready."""
    if not gw.skills.is_recharged(skill):
        return False
    is_used = gw.skills.use_skill(skill, target)
    gw.sleep(pause)
    return is_used
