"""Runs to the chest in Bukdek Byway and opens it.

Ported from src/runs/BukdekByway.au3 of BotsHub, by GitHub Copilot, Copyright 2026, Apache License 2.0. Changed: written in
Python for Rust4GW. Its step to the left around an NPC in the town is not needed: the way out finds a way around by itself.
"""

import gw
from gw import AREA, COMPASS, SPELLCAST
from support import ChestWalk, check_lockpicks, leave_outpost

# Through the streets. The last point is the exit
WAY_OUT = [
    (2877, -1478), (2949, -1476), (3007, -1475), (3057, -1498), (3065, -1557),
    (3057, -1752), (3055, -1868), (3050, -2104), (3043, -2222), (2991, -2568),
    (2942, -2916), (2905, -3261), (2869, -3610), (2833, -3955), (2803, -4247),
    (2855, -4409), (2928, -4500), (3005, -4586), (3082, -4674), (3161, -4762),
    (3200, -4805),
]
WAY_BACK = [(-6595, 20254)]

# The skills of the build in the JSON file. The others stay unused
HEART_OF_SHADOW = 5
I_AM_UNSTOPPABLE = 6
SHADOW_FORM = 8

# The last point is just before the chest
WAY = [
    (-6737, 19698), (-6606, 19255), (-6475, 18824), (-5997, 18216), (-5364, 17548), (-4921, 17119),
    (-4436, 16733), (-3891, 16443), (-3586, 16391), (-2976, 16489), (-2054, 16606), (-1513, 16636),
    (-900, 16661), (-284, 16699), (169, 16781), (933, 16927), (1546, 17019), (2167, 17086),
    (2628, 17066), (3083, 16945), (3340, 16600), (3517, 16238), (3698, 15645), (3749, 15481),
]
# This close to the last point it uses its skills, 3 to 4 seconds before it is there
PREPARE_RANGE = 1400
WAY_LIMIT = 180


def run(gw):
    check_lockpicks()
    # The chest is only at its fixed place if the party has been in the area before. After resigning it still is
    leave_outpost(WAY_OUT, "BUKDEK_BYWAY", WAY_BACK)
    gw.step(1, 2, "Running to the chest")
    run_to_chest()
    gw.step(2, 2, "Opening the chest")
    opened = gw.items.open_chests(COMPASS, ChestWalk(survive, get_free))
    gw.agents.check_alive()
    if opened == 0:
        gw.warn("No chest was opened")
    else:
        gw.info(f"Opened {opened} chests")


def run_to_chest():
    until = gw.now() + WAY_LIMIT
    is_prepared = False
    for point in WAY:
        if gw.now() > until:
            raise gw.Error(f"did not get to the chest in {WAY_LIMIT} seconds")
        # Goes on without having arrived if something is in the way, as the original
        gw.move.run_to(point, timeout=max(until - gw.now(), 1))
        gw.sleep_about(0.1)
        if not is_prepared and gw.agents.player().distance_to(WAY[-1]) <= PREPARE_RANGE:
            gw.skills.use_skill(SHADOW_FORM)
            gw.skills.use_skill(I_AM_UNSTOPPABLE)
            gw.sleep_about(0.2)
            is_prepared = True


def can_use(skill, energy):
    return gw.agents.player().energy >= energy and gw.skills.is_recharged(skill)


def survive():
    foe = next(iter(gw.agents.foes()), None)
    if foe is None:
        return
    far = gw.agents.player().distance_to(foe)
    if far < AREA and can_use(I_AM_UNSTOPPABLE, 5):
        gw.skills.use_skill(I_AM_UNSTOPPABLE)
    if far < SPELLCAST + 200 and can_use(SHADOW_FORM, 10):
        gw.skills.use_skill(SHADOW_FORM)


def get_free():
    if gw.skills.is_recharged(HEART_OF_SHADOW):
        gw.skills.use_skill(HEART_OF_SHADOW, next(iter(gw.agents.foes()), None))
