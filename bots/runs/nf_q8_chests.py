"""Runs along Barbarous Shore, past all foes, and opens the chests on the way.

Ported from src/runs/NfQ8ChestRun.au3 of BotsHub, by GitHub Copilot after an older bot whose authors it names, Apache License
2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import AREA, SPELLCAST
from support import check_lockpicks, somebody_behind

WAY_OUT = [(-17236, 17474), (-15948, 18021), (-14576, 18262), (-14012, 18242)]

# The skills of the build in the JSON file
SHADOW_FORM = 1
I_AM_UNSTOPPABLE = 2
HEART_OF_SHADOW = 3
DASH = 4
WATCH_YOURSELF = 5
DWARVEN_STABILITY = 6
SHROUD_OF_DISTRESS = 7
SHADOW_SANCTUARY = 8

# At each of them it looks for chests
SPOTS = [
    (-12500, 16927),
    (-14297, 9845),
    (-15181, 4585),
    (-10928, 3532),
    (-7707, -788),
    (-8874, 278),
    (-13019, -964),
    (-13406, -6590),
    (-11265, -7448),
    (-12159, -11117),
    (-15328, -15860),
    (-10044, -14745),
    (-7752, -7671),
]

# How often the player stands still before Heart of Shadow is used
BLOCKED = 10
# The original has no limit for this one, and tries for ever
SPOT_LIMIT = 120


def run(gw):
    check_lockpicks()
    gw.travel.leave_outpost(WAY_OUT, "BARBAROUS_SHORE")
    opened = 0
    for number, spot in enumerate(SPOTS, start=1):
        gw.step(number, len(SPOTS), f"Spot {number}")
        run_to(spot)
        opened += gw.items.open_chests(SPELLCAST, survive)
        gw.agents.check_alive()
    gw.info(f"Opened {opened} chests")
    if opened == 0:
        raise gw.Error("no chest was opened")


def run_to(spot):
    until = gw.now() + SPOT_LIMIT
    blocked = 0
    gw.move.start(spot)
    while gw.agents.player().distance_to(spot) > 100:
        if gw.now() > until:
            gw.warn(f"Did not get to {spot} in {SPOT_LIMIT} seconds")
            return
        run_faster()
        keep_going()
        stay_alive()

        if not gw.agents.player().is_moving:
            blocked += 1
            gw.move.start(spot)
        if blocked > BLOCKED and gw.skills.is_recharged(HEART_OF_SHADOW):
            blocked = 0
            gw.skills.use_skill(HEART_OF_SHADOW, somebody_behind(spot))
        gw.sleep(0.12)
        gw.agents.check_alive()


def run_faster():
    # Read once, as in the original: what the first skills cost does not count for the later ones
    energy = gw.agents.player().energy
    if energy >= 5 and is_over(DWARVEN_STABILITY):
        gw.skills.use_skill(DWARVEN_STABILITY)
    if energy >= 8:
        gw.skills.use_skill(DASH)
    if energy >= 11 and is_over(DASH):
        gw.skills.use_skill(SHADOW_SANCTUARY)
    if energy >= 15 and is_over(SHADOW_SANCTUARY) and is_over(DASH):
        gw.skills.use_skill(WATCH_YOURSELF)


def keep_going():
    is_down = gw.agents.player().is_knocked_down and gw.agents.player().energy >= 5
    if is_down or gw.skills.has_effect("CRIPPLED"):
        gw.skills.use_skill(I_AM_UNSTOPPABLE)


def stay_alive():
    if gw.agents.player().health < 0.9 and can_use(SHROUD_OF_DISTRESS, 10) and is_over(SHROUD_OF_DISTRESS):
        # Dazed, casting takes twice as long and every hit ends it
        if not gw.skills.has_effect("DAZED") or is_nearest_foe(lambda far: far >= 1300):
            gw.skills.use_skill(SHROUD_OF_DISTRESS)
    if gw.agents.player().health < 0.7 and can_use(SHADOW_FORM, 5):
        if is_nearest_foe(lambda far: far <= 1400) and not gw.skills.has_effect("DAZED"):
            gw.skills.use_skill(SHADOW_FORM)
    if gw.agents.player().health < 0.5 and gw.agents.player().energy >= 5:
        if gw.skills.is_recharged(SHADOW_SANCTUARY):
            gw.skills.use_skill(SHADOW_SANCTUARY)
        elif gw.skills.is_recharged(HEART_OF_SHADOW):
            gw.skills.use_skill(HEART_OF_SHADOW)


def survive():
    """On the way to chests and items."""
    if can_use(I_AM_UNSTOPPABLE, 5) and is_nearest_foe(lambda far: far < AREA):
        gw.skills.use_skill(I_AM_UNSTOPPABLE)
    if can_use(SHADOW_FORM, 20) and is_nearest_foe(lambda far: far < SPELLCAST + 400):
        gw.skills.use_skill(SHADOW_FORM)
    gw.sleep_about(0.12)


def can_use(skill, energy):
    return gw.agents.player().energy >= energy and gw.skills.is_recharged(skill)


def is_over(slot):
    """The effect of the skill in this slot is not there."""
    skill = gw.skills.skillbar()[slot - 1].skill
    return skill is None or not gw.skills.has_effect(skill)


def is_nearest_foe(at):
    """Whether there is a foe, and its distance is right."""
    foe = next(iter(gw.agents.foes()), None)
    return foe is not None and at(gw.agents.player().distance_to(foe))
