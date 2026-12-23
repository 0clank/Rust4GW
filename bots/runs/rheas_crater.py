"""Runs through Rhea's Crater from the shrine in its middle, and opens the chests near it and on the way to the left.

Ported from src/runs/OutcastRheasCrater.au3 of BotsHub, by caustic-kronos, with Gahais and GitHub Copilot, Copyright 2025
caustic-kronos, Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import COMPASS, SPIRIT
from support import ChestWalk, can_use, check_lockpicks, others_near

# The last point is the exit
WAY_OUT = [(-11433, -20959), (-11324, -19153), (-11213, -18352), (-11133, -18232)]

# The skills of the build in the JSON file
DASH = 1
NATURAL_STRIDE = 2
SHADOW_FORM = 3
I_AM_UNSTOPPABLE = 4
DWARVEN_STABILITY = 5
HEART_OF_SHADOW = 6
DEATHS_CHARGE = 7
DEADLY_PARADOX = 8

WEAPON_SET = 3

HEROES_AT = (-10680, -18420)
# Between the first foes, who are to kill the player
DEATH_AT = (-7957, -19461)
SHRINE = (24, 3673)

# To the left of the shrine. Without a chest on the right it takes all points, and otherwise only the last one
TO_LEFT = [(-704, 2890), (-1085, 1581), (-1450, 980)]
LEFT = [(-2173, -377), (-3212, -1015), (-3834, -1097), (-4149, -1120), (-4995, -1261), (-5022, -1190)]

# The original has no limit for this one
POINT_LIMIT = 120
DEATH_WALK_LIMIT = 30
DEATH_LIMIT = 30
REVIVAL_LIMIT = 40


def run(gw):
    check_lockpicks()
    gw.travel.leave_outpost(WAY_OUT, "RHEAS_CRATER")
    gw.step(1, 3, "Dying to get to the shrine")
    go_to_shrine()

    gw.step(2, 3, "The chest near the shrine")
    me = gw.agents.player()
    chests = gw.items.chests(COMPASS, SHRINE)
    nearest = min(chests, key=me.distance_to, default=None)
    opened = 0
    if nearest is not None:
        if not run_to(nearest.position, False):
            raise gw.Error("did not get to the chest near the shrine")
        opened += open_chests(COMPASS)

    gw.step(3, 3, "The way to the left")
    opened += open_on_the_left(TO_LEFT if nearest is None else TO_LEFT[-1:])
    gw.info(f"Opened {opened} chests")


def go_to_shrine():
    gw.party.call_all_back()
    gw.party.flag_party(HEROES_AT)
    run_into_death()
    gw.wait_until("dying at the first foes", DEATH_LIMIT, is_dead, 0.2)
    gw.wait_until("coming back to life at the shrine", REVIVAL_LIMIT, lambda: not is_dead(), 0.3)
    gw.party.call_all_back()
    if gw.agents.player().distance_to(SHRINE) > 1800 and not gw.move.run_to(SHRINE):
        raise gw.Error("the player came back to life somewhere else than at the shrine")


def run_into_death():
    """Only runs faster, and does nothing to stay alive."""
    gw.party.change_weapon_set(WEAPON_SET)
    until = gw.now() + DEATH_WALK_LIMIT
    blocked = 0
    gw.move.start(DEATH_AT)
    while not is_dead() and gw.agents.player().distance_to(DEATH_AT) > 120 and blocked < 20 and gw.now() < until:
        if can_use(DASH, 5):
            gw.skills.use_skill(DASH)
        me = gw.agents.player()
        if not me.is_moving and not me.is_dead:
            blocked += 1
            gw.move.start(DEATH_AT)
        gw.sleep_about(0.18)


def open_on_the_left(way):
    for point in way:
        if not run_to(point, True):
            return 0
    chest = next(iter(gw.items.chests(SPIRIT)), None)
    if chest is not None and run_to(chest.position, True):
        opened = open_chests(SPIRIT)
        if opened > 0:
            return opened
    for point in LEFT:
        if not run_to(point, True):
            return 0
        opened = open_chests(SPIRIT)
        if opened > 0:
            return opened
    # One that could not be reached is tried once more
    return open_chests(SPIRIT)


def open_chests(distance):
    opened = gw.items.open_chests(distance, ChestWalk(lambda: keep_up(True), get_free))
    gw.agents.check_alive()
    return opened


def run_to(point, always_unstoppable):
    """False if something is in the way."""
    gw.party.change_weapon_set(WEAPON_SET)
    until = gw.now() + POINT_LIMIT
    # How often the player stood still on the whole way, also while it used a skill
    blocked = 0
    tries = 0
    gw.move.start(point)
    while gw.agents.player().distance_to(point) > 120 and blocked < 24 and gw.now() < until:
        keep_up(always_unstoppable)
        if not gw.agents.player().is_moving:
            blocked += 1
            if blocked >= 6 and blocked % 3 == 0 and tries < 4:
                tries += 1
                get_past(point, always_unstoppable)
            gw.move.start(point)
        gw.sleep_about(0.22)
        gw.agents.check_alive()
    for _ in range(2):
        if gw.agents.player().distance_to(point) <= 200:
            return True
        get_past(point, always_unstoppable)
        gw.agents.check_alive()
    if gw.agents.player().distance_to(point) <= 200:
        return True
    gw.warn(f"Something is in the way to {tuple(point)}")
    return False


def keep_up(always_unstoppable):
    """The original also has a use for Heart of Shadow and Death's Charge with less than 0.65 and 0.6 points of health. It most
    likely means parts of the health, but as it is, that never happens."""
    if can_use(SHADOW_FORM, 20):
        if gw.skills.use_skill(DEADLY_PARADOX):
            gw.sleep_about(0.03)
        gw.skills.use_skill(SHADOW_FORM)
    if can_use(DWARVEN_STABILITY, 5):
        gw.skills.use_skill(DWARVEN_STABILITY)
    if can_use(DASH, 5):
        gw.skills.use_skill(DASH)
    is_crippled = gw.skills.has_effect("CRIPPLED")
    if is_crippled and can_use(NATURAL_STRIDE, 5):
        gw.skills.use_skill(NATURAL_STRIDE)
    if (is_crippled or always_unstoppable) and can_use(I_AM_UNSTOPPABLE, 5):
        gw.skills.use_skill(I_AM_UNSTOPPABLE)


def get_free():
    """On the way to a chest or an item."""
    x, y = gw.agents.player().position
    get_past((x + 120, y + 80), True)


def get_past(point, always_unstoppable):
    """Teleports with both skills for that, and then takes a step to both sides."""
    keep_up(always_unstoppable)
    if can_use(DASH, 5):
        gw.skills.use_skill(DASH)
    if can_use(HEART_OF_SHADOW, 5):
        gw.skills.use_skill(HEART_OF_SHADOW, max(others_near(), key=distance_to_player, default=None))
        gw.sleep_about(0.12)
    foe = next((foe for foe in gw.agents.foes(COMPASS) if distance_to_player(foe) >= 450), None)
    if foe is not None and can_use(DEATHS_CHARGE, 5):
        gw.skills.use_skill(DEATHS_CHARGE, foe)
        gw.sleep_about(0.12)
    x, y = gw.agents.player().position
    for step in [(x + 180, y + 120), (x - 180, y - 120)]:
        gw.move.start(step)
        gw.sleep_about(0.12)
    gw.move.start(point)


def distance_to_player(agent):
    return gw.agents.player().distance_to(agent)


def is_dead():
    return gw.agents.player().is_dead
