"""Practises the fight of an assassin with a scythe under Shadow Form, for the Chaos Plains of the Underworld.

On the Isle of the Nameless it fights practice targets, which costs nothing. As a variant, it does in the Underworld what is
practised here: it clears the first chamber, runs through the mountains and fights at the first spot of the plains.

Ported from src/missions/UnderworldPlainsTrainer.au3 of BotsHub, by GitHub Copilot, Copyright 2026, Apache License 2.0.
Changed: written in Python for Rust4GW, without the recorder, the modes for finding mistakes and the parts that nothing calls.
The original is not finished: its author calls it a scaffold, and its models of foes temporary.
"""

import gw
from gw import ADJACENT
from realm import UNDERWORLD, enter, fight_to, take_quest
from underworld import LOST_SOUL, go_to_lost_soul

ISLES = ["ISLE_OF_THE_NAMELESS_1", "ISLE_OF_THE_NAMELESS_2"]

# The skills of the build in the JSON file
DEADLY_PARADOX = 1
SHADOW_FORM = 2
SHROUD_OF_DISTRESS = 3
CRITICAL_AGILITY = 4
SIGNET_OF_MYSTIC_SPEED = 5
GRENTHS_AURA = 6
SAND_SHARDS = 7
DARK_ESCAPE = 8

# Weapon sets
SPEAR = 3
SCYTHE = 4

# Skills are renewed when their effect lasts no longer than this. For Shadow Form the original has 2.6, but `gw.move.run_to`
# renews nothing for a second when somebody is in the way
SHADOW_FORM_LEFT = 3.7
SHROUD_LEFT = 2.5
AGILITY_LEFT = 2
ENCHANTMENTS_LEFT = 2.5
# Energy for the next Shadow Form, and what is kept while it still lasts long
FOR_SHADOW_FORM = 15
BUFFER = 2
SOFT_RESERVE = 8
SAFE_FOR = 7

COMBAT_RANGE = 1350
PRACTICE_FOR = 3 * 60
ATTACK_EVERY = 0.65
RETARGET_EVERY = 0.85
# For one attempt to walk somewhere. The original has none
WALK_LIMIT = 60

AFTER_QUEST = [
    (187, 6606), (-1977, 5802), (-1207, 6524), (-1361, 7832), (-805, 8886), (553, 9338), (-1495, 10562), (-2824, 10222),
]
OUT_OF_CHAMBER = [
    (-1207, 6524), (-2020, 5836), (-2894, 4956), (-3138, 3798), (-3105, 3253), (-3402, 2211),
    (-3519, 1212), (-2547, 1475), (-1432, 1779), (-391, 1687), (897, 1816), (1943, 2835),
]
TO_MOUNTAINS = [(3017, 2140), (6290, 1341), (6732, 1744), (7905, 265)]
GATE = (7905, 265)
THROUGH_GATE = [(8021, -275), (8824, -1125), (8385, -2335), (8274, -4431)]
AFTER_GATE = [(8380, -6554), (7798, -7798), (8873, -8096)]
SAFE_SPOT = (8928, -9935)
SAFE_SPOT_FROM = 2600
PLAINS = (10861, -10415)

# As recorded by the author. The list of models of the original calls 2377 a Banished Dream Rider
BANISHED_DREAM_RIDER = 2376
WAILING_LORD = 2377
SPECTRE = 2380
PULL_FROM = 6000
FEW_SPECTRES = 3
MANY_SPECTRES = 10


def run(gw):
    practise()


# On the Isle of the Nameless


def practise():
    if not any(gw.map.is_on(isle) for isle in ISLES):
        raise gw.Refused("go to the Isle of the Nameless first, through the Great Temple of Balthazar, and start the bot there")
    target = find_target()
    if target is None:
        raise gw.Refused("there is nothing to attack. Go to a practice target, or select one")
    gw.step(1, 1, "Fighting practice targets")
    until = gw.now() + PRACTICE_FOR
    attacked_at = targeted_at = gw.now()
    while gw.now() < until:
        gw.agents.check_alive()
        keep_up(is_fighting=True)
        target = gw.agents.agent(target) if target else None
        if not is_valid(target):
            target = find_target()
            if target is None:
                gw.sleep(0.16)
                continue
        if target.distance_to(gw.agents.player()) > ADJACENT + 80:
            gw.move.run_to(target, ADJACENT, keep_up, WALK_LIMIT)
        if gw.now() - targeted_at > RETARGET_EVERY:
            current = gw.agents.target()
            if current is None or current.id != target.id:
                gw.agents.change_target(target)
            targeted_at = gw.now()
        if gw.now() - attacked_at > ATTACK_EVERY:
            gw.agents.attack(target)
            attacked_at = gw.now()
        gw.sleep(0.12)
    gw.agents.check_alive()


def find_target():
    """The one that the user has selected, or the nearest."""
    target = gw.agents.target()
    return target if is_valid(target) else next(iter(gw.agents.foes(gw.COMPASS)), None)


def is_valid(target):
    return target is not None and target.allegiance == "foe" and not target.is_dead and target.health > 0


# In the Underworld


def play_in_underworld(with_scroll):
    gw.party.change_weapon_set(SPEAR)
    gw.step(1, 5, "Entering the Underworld")
    enter(UNDERWORLD, with_scroll)
    gw.step(2, 5, "The Chamber")
    clear_chamber()
    gw.step(3, 5, "Leaving the chamber")
    run_along(OUT_OF_CHAMBER, 310, 22)
    gw.step(4, 5, "Running through the mountains")
    run_through_mountains()
    gw.step(5, 5, "Fighting in the Chaos Plains")
    fight_in_plains()


def clear_chamber():
    go_to_lost_soul(until=keep_up_in_fight)
    # Nothing is renewed while they talk
    keep_up()
    take_quest("CLEAR_THE_CHAMBER", LOST_SOUL)
    for point in AFTER_QUEST:
        if gw.quests.has_reward("CLEAR_THE_CHAMBER"):
            return
        fight_to(point, until=keep_up_in_fight)
    if not gw.quests.has_reward("CLEAR_THE_CHAMBER"):
        gw.warn("The quest Clear The Chamber is not done yet. Going on")


def run_through_mountains():
    gw.party.change_weapon_set(SPEAR)
    gw.sleep(0.2)
    gw.party.change_weapon_set(SPEAR)
    wait_for_energy()
    begin_fresh()
    # They come along and help
    gw.party.call_all_back()
    gw.sleep_about(0.35)

    run_along(TO_MOUNTAINS, 310, 22)
    run_along([GATE], 250, 9)
    gw.party.change_weapon_set(SPEAR)
    renew_all()
    use(DARK_ESCAPE, 0.09)
    run_along(THROUGH_GATE, 340, 14)
    run_along(AFTER_GATE, 320, 17)
    if gw.agents.player().distance_to(SAFE_SPOT) > SAFE_SPOT_FROM:
        raise gw.Error("the safe spot is too far away")
    gw.party.change_weapon_set(SPEAR)
    use(DARK_ESCAPE, 0.09)
    run_to(SAFE_SPOT, 260, 7, is_running=False)


def fight_in_plains():
    gw.party.change_weapon_set(SCYTHE)
    hold(SAFE_SPOT, 12)
    run_to(PLAINS, 260, 12)
    pull_and_kill(BANISHED_DREAM_RIDER, 4)
    pull_and_kill(WAILING_LORD, 4)
    pull_and_kill(SPECTRE, 7)
    # Whatever is left
    fight_for(9)


def wait_for_energy():
    """Goes on in the end with what there is, and so does the next one."""
    until = gw.now() + 12
    while gw.now() < until:
        gw.agents.check_alive()
        keep_up()
        if gw.agents.player().energy >= 43 and has_defense():
            return
        gw.sleep(0.12)
    gw.info("There is not much energy for the way")


def begin_fresh():
    until = gw.now() + 6.5
    while gw.now() < until:
        gw.agents.check_alive()
        gw.party.change_weapon_set(SPEAR)
        keep_up()
        if gw.agents.player().energy >= 44:
            renew_all()
            if has_defense():
                return
        gw.sleep(0.12)
    gw.info("Going without fresh enchantments")


def pull_and_kill(model, passes):
    """Runs to the nearest one of a kind and back to the anchor, and kills those that come along."""
    for number in range(1, passes + 1):
        gw.agents.check_alive()
        target = next((foe for foe in gw.agents.foes(PULL_FROM) if foe.model == model), None)
        if target is None:
            return
        gw.party.change_weapon_set(SPEAR)
        gw.agents.change_target(target)
        gw.agents.attack(target)
        run_to(target.position, 380, 4.5)
        run_to(PLAINS, 260, 7)

        seconds = 5.5
        if model == SPECTRE:
            count = sum(foe.model == SPECTRE for foe in gw.agents.foes(1200))
            gw.info(f"{count} spectres have come along")
            if count < FEW_SPECTRES and number < passes:
                continue
            seconds = 8.5 if count >= MANY_SPECTRES else 7
        gw.party.change_weapon_set(SCYTHE)
        fight_for(seconds)


def fight_for(seconds):
    until = gw.now() + seconds
    while gw.now() < until:
        gw.agents.check_alive()
        keep_up(is_fighting=True)
        foes = gw.agents.foes(COMBAT_RANGE)
        if foes:
            gw.agents.change_target(foes[0])
            gw.agents.attack(foes[0])
            # Here the original no longer keeps energy for Shadow Form
            for skill, name, left in [
                (CRITICAL_AGILITY, "CRITICAL_AGILITY", AGILITY_LEFT),
                (GRENTHS_AURA, "GRENTHS_AURA", ENCHANTMENTS_LEFT),
                (SAND_SHARDS, "SAND_SHARDS", ENCHANTMENTS_LEFT),
            ]:
                if gw.skills.effect_time_left(name) <= left:
                    gw.skills.use_skill(skill)
        gw.sleep(0.1)
    gw.agents.check_alive()


def hold(at, seconds):
    until = gw.now() + seconds
    while gw.now() < until:
        gw.agents.check_alive()
        keep_up()
        me = gw.agents.player()
        if not me.is_moving and me.distance_to(at) > 180:
            gw.move.start(at)
        gw.sleep(0.09)


# Walking


def run_along(points, close, limit):
    for point in points:
        run_to(point, close, limit)


def run_to(to, close, limit, is_running=True):
    """Under Shadow Form, and with Dark Escape if `is_running`. It tries again until `limit` if something is in the way."""
    until = gw.now() + limit
    while True:
        gw.move.run_to(to, 25, lambda: keep_up(is_running=is_running), WALK_LIMIT)
        if gw.agents.player().distance_to(to) <= close:
            return
        if gw.now() > until:
            raise gw.Error(f"did not get to {to}")
        gw.sleep(0.2)


# Staying alive


def keep_up_in_fight():
    """For `until` of a fight, which goes on."""
    me = gw.agents.player()
    if not me.is_dead and not me.is_casting:
        keep_up()
    return False


def keep_up(is_fighting=False, is_running=False):
    energy = gw.agents.player().energy
    is_ready = gw.skills.is_recharged(SHADOW_FORM) and energy >= FOR_SHADOW_FORM
    if is_ready and shadow_form_left() <= SHADOW_FORM_LEFT:
        # In this order nothing interrupts it
        use(SIGNET_OF_MYSTIC_SPEED, 0.09)
        use(DEADLY_PARADOX, 0.09)
        use(SHADOW_FORM, 0.13)
        if shroud_left() <= SHROUD_LEFT:
            use(SHROUD_OF_DISTRESS, 0.08)
        if is_running:
            use(DARK_ESCAPE, 0.07)
        return

    if shroud_left() <= SHROUD_LEFT and can_spend(5):
        use(SHROUD_OF_DISTRESS, 0.07)
    if is_running:
        use(DARK_ESCAPE, 0.07)
    if not is_fighting or gw.agents.foes_in_range(COMBAT_RANGE) == 0:
        return

    if gw.skills.effect_time_left("CRITICAL_AGILITY") <= AGILITY_LEFT and can_spend(5):
        gw.skills.use_skill(CRITICAL_AGILITY)
    # More is kept shortly before the next Shadow Form
    reserve = FOR_SHADOW_FORM + BUFFER if shadow_form_left() <= SAFE_FOR else SOFT_RESERVE
    for skill, name in [(GRENTHS_AURA, "GRENTHS_AURA"), (SAND_SHARDS, "SAND_SHARDS")]:
        if gw.skills.effect_time_left(name) <= ENCHANTMENTS_LEFT and gw.agents.player().energy >= reserve + 10:
            gw.skills.use_skill(skill)


def renew_all():
    """All of it before danger, whatever still lasts."""
    use(SIGNET_OF_MYSTIC_SPEED, 0.09)
    use(DEADLY_PARADOX, 0.09)
    if gw.agents.player().energy >= FOR_SHADOW_FORM:
        use(SHADOW_FORM, 0.12)
    if can_spend(5):
        use(SHROUD_OF_DISTRESS, 0.08)


def use(skill, pause):
    if gw.skills.is_recharged(skill):
        gw.skills.use_skill(skill)
        gw.sleep(pause)


def can_spend(points):
    return gw.agents.player().energy >= FOR_SHADOW_FORM + points + BUFFER


def has_defense():
    return shadow_form_left() > 2.5 and shroud_left() > 1.2


def shadow_form_left():
    return time_left("SHADOW_FORM")


def shroud_left():
    return time_left("SHROUD_OF_DISTRESS")


def time_left(skill):
    """On the isle, the version for fights between players can count."""
    return max(gw.skills.effect_time_left(skill), gw.skills.effect_time_left(f"{skill}_PVP"))
