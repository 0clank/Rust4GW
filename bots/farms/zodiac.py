"""Runs past the dredges of Urgoz' Warren, and kills four groups of Greater Blood Drinkers under Shadow Form with Whirling
Defense and Winnowing.

Ported from src/farms/Zodiac.au3 and lib/Utils.au3 of BotsHub, by caustic-kronos, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import math
from datetime import datetime, timedelta, timezone

import gw
from gw import ADJACENT, AREA, EARSHOT, NEARBY, SPELLCAST, SPIRIT

WARREN = "URGOZS_WARREN"
# Nobody can travel there. Whoever is there already needs no other scroll
STAY_IN = WARREN

# The bonus week of the Factions elite missions comes back every nine weeks, and this one began on a Monday
FACTIONS_WEEK = datetime(2026, 7, 13, 15, tzinfo=timezone.utc)
ROTATION = timedelta(weeks=9)
SCROLL = "URGOZ_SCROLL"
VASH = (4050, -2150)
ENTER = [0x81, 0x800009, 0x80000B]

# The skills of the builds in the JSON file
DWARVEN_STABILITY = 1
DEADLY_PARADOX = 2
SHADOW_FORM = 3
SHROUD_OF_DISTRESS = 4
I_AM_UNSTOPPABLE = 5
STORM_CHASER = 6
WHIRLING_DEFENSE = 7
WINNOWING = 8

HERO = 1
VOCAL_WAS_SOGOLON = 1
FALL_BACK = 2
ENDURING_HARMONY = 4
MAKE_HASTE = 5
CAUTERY_SIGNET = 8

GREATER_BLOOD_DRINKER = 3794

# Shadow Form is used again after this long
SHADOW_FORM_EVERY = 20
# So many drinkers together are enough
MOST = 7
# With so few left, only those that are nearly dead are killed
FEW = 2
NEARLY_DEAD = 0.15

# The original has no limits for these, but for the whole run
WALK_LIMIT = 60
CLOSE_IN_LIMIT = 60
FINISH_LIMIT = 60

STEPS = 5


def run(gw):
    gw.step(1, STEPS, "Getting into Urgoz' Warren")
    if not gw.map.is_on(WARREN):
        go_to_warren()
    gw.sleep(1)
    gw.travel.enter_challenge(WARREN)

    ranger = Ranger()
    run_past_dredges()
    was_there = [group(ranger) for group in (first_group, second_group, third_group, last_group)]
    if not any(was_there):
        raise gw.Error("there were no Greater Blood Drinkers")


# The way in


def is_factions_week(now):
    return (now - FACTIONS_WEEK) % ROTATION < timedelta(weeks=1)


def go_to_warren():
    if is_factions_week(datetime.now(timezone.utc)):
        gw.info("In this bonus week, Vash lets the party in for free")
        gw.travel.travel_to("KAINENG_CENTER")
        gw.move.move_to((3096, -1984))
        gw.npc.talk(VASH, dialogs=ENTER)
        missing = "Vash did not let the party into Urgoz' Warren. No scroll was used"
    else:
        use_scroll()
        missing = "the scroll did not lead into Urgoz' Warren. Look whether it is used up"
    try:
        gw.map.wait_for_map(WARREN)
    except gw.Timeout:
        raise gw.Refused(missing) from None


def use_scroll():
    gw.info("Using a scroll to enter Urgoz' Warren")
    try:
        if not gw.items.use_item(SCROLL):
            raise gw.Refused("there is no Passage Scroll to Urgoz' Warren in the bags or in the storage chest")
    except gw.CommandLost as error:
        # Perhaps it was only slow. Another try could cost another scroll
        gw.warn(f"{error}")


# The way


def run_past_dredges():
    gw.skills.start_hero_skill(HERO, FALL_BACK)
    gw.skills.start_hero_skill(HERO, VOCAL_WAS_SOGOLON)
    gw.skills.use_skill(DWARVEN_STABILITY)
    gw.move.run_to((12450, 8900), 0)
    gw.party.flag_hero(HERO, (12475, 9950))
    gw.sleep_about(0.5)
    me = gw.agents.player()
    gw.skills.use_hero_skill(HERO, ENDURING_HARMONY, me)
    gw.skills.start_hero_skill(HERO, MAKE_HASTE, me)
    gw.sleep_about(0.1)
    gw.party.flag_hero(HERO, (15400, 9300))

    # So fast that the foes give up
    gw.skills.use_skill(STORM_CHASER)
    gw.skills.use_skill(I_AM_UNSTOPPABLE)
    for point in [(11700, 7450), (9500, 6500), (8000, 4500)]:
        gw.move.run_to(point, NEARBY)
    gw.agents.check_alive()
    cure()


def cure():
    if gw.agents.player().has_condition:
        gw.skills.start_hero_skill(HERO, CAUTERY_SIGNET)


def first_group(ranger):
    gw.step(2, STEPS, "First group")
    gw.move.run_to((5760, 3168))
    ranger.wait_for_ball((6500, 3250))
    return ranger.kill_group((6500, 3250))


def second_group(ranger):
    gw.step(3, STEPS, "Second group")
    ranger.wait_for_shadow_form()
    ranger.go_to((7000, 2700))
    gw.skills.use_skill(I_AM_UNSTOPPABLE)
    ranger.go_to((8000, 1500))
    ranger.go_to((9000, 250))
    cure()
    ranger.go_to((10390, -1015))
    ranger.wait_for_ball((9750, -550))
    return ranger.kill_group((9750, -550))


def third_group(ranger):
    gw.step(4, STEPS, "Third group")
    ranger.wait_for_shadow_form()
    ranger.go_to((12000, -500))
    gw.skills.use_skill(I_AM_UNSTOPPABLE)
    for point in [(14000, -700), (14700, -200), (16200, 900)]:
        ranger.go_to(point)
    cure()
    ranger.go_to((17300, 1800))
    ranger.go_to((19100, 3100))
    ranger.wait_for_ball((18300, 3000))
    return ranger.kill_group((18300, 3000))


def last_group(ranger):
    gw.step(5, STEPS, "Last group")
    for point in [(17300, 1800), (16600, 1100), (16200, 800)]:
        ranger.go_to(point, is_fast=False)
        gw.items.open_chests(AREA)
        gw.agents.check_alive()
    ranger.go_to((15300, 250), is_fast=False)
    group = drinkers(SPIRIT)
    ranger.stay_alive()
    if group:
        # Close enough to be seen
        gw.move.approach(group[0], EARSHOT - 200)
        gw.sleep(2)
    ranger.go_to((15615, 480), is_fast=False)
    ranger.wait_for_ball((14800, -100))
    return ranger.kill_group((14800, -100))


# The fights


def drinkers(distance=None, around=None):
    return [foe for foe in gw.agents.foes(distance, around) if foe.model == GREATER_BLOOD_DRINKER]


def middle_of_drinkers(around):
    """The middle of the group that is nearest to a point. None if there are none."""
    nearest = next(iter(drinkers(around=around)), None)
    if nearest is None:
        return None
    group = drinkers(AREA, nearest)
    # They walk while they are read
    places = [foe.position for foe in group or [nearest]]
    return gw.Position(sum(place.x for place in places) / len(places), sum(place.y for place in places) / len(places))


def energy():
    return gw.agents.player().energy


class Ranger:
    """The player, and when the skills that keep him alive were used last."""

    def __init__(self):
        self.used_at = {}

    def since(self, skill):
        return gw.now() - self.used_at.get(skill, -math.inf)

    def use(self, skill):
        gw.skills.use_skill(skill)
        self.used_at[skill] = gw.now()

    # Staying alive

    def stay_alive(self, is_fast=False):
        self.renew_shadow_form(is_fast)
        self.renew_shroud()

    def renew_shadow_form(self, is_fast):
        if self.since(SHADOW_FORM) <= SHADOW_FORM_EVERY or energy() < 20:
            return
        # Deadly Paradox late in the casting of Shadow Form
        gw.skills.use_skill_with(SHADOW_FORM, DEADLY_PARADOX, 0.75)
        self.used_at[SHADOW_FORM] = gw.now()
        if not is_fast:
            return
        if self.since(DWARVEN_STABILITY) > 32 and energy() >= 9:
            gw.sleep(0.05)
            self.use(DWARVEN_STABILITY)
            gw.sleep(0.05)
        gw.skills.use_skill(STORM_CHASER)
        gw.sleep(0.05)

    def renew_shroud(self):
        if self.since(SHROUD_OF_DISTRESS) > 62 and self.since(SHADOW_FORM) < 18 and energy() >= 10:
            self.use(SHROUD_OF_DISTRESS)

    def wait_for_shadow_form(self):
        """If it does not last for the way to the next group, waits until it can be used again."""
        if self.since(SHADOW_FORM) <= 10 and energy() >= 14:
            return
        while self.since(SHADOW_FORM) < SHADOW_FORM_EVERY:
            self.renew_shroud()
            gw.sleep_about(0.2)
            gw.agents.check_alive()
        self.renew_shadow_form(True)

    def go_to(self, point, is_fast=True):
        until = gw.now() + WALK_LIMIT
        while gw.agents.player().distance_to(point) > NEARBY:
            if gw.now() > until:
                raise gw.Error(f"the player did not get to {point}")
            self.stay_alive(is_fast)
            gw.items.use_consumables()
            gw.move.start(point)
            gw.sleep_about(0.25)
            gw.agents.check_alive()

    # Killing

    def wait_for_ball(self, point):
        """Until the drinkers have come and stand close together, for 12 seconds at most."""
        start = gw.now()
        while not drinkers(SPELLCAST, point) and gw.now() - start < 4:
            self.stay_alive(True)
            gw.sleep_about(0.2)
            gw.agents.check_alive()
        middle = point
        count = 0
        while count < MOST and gw.now() - start < 12:
            self.stay_alive(True)
            middle = middle_of_drinkers(middle) or middle
            count = len(drinkers(NEARBY, middle))
            gw.sleep_about(0.2)
            gw.agents.check_alive()

    def kill_group(self, point):
        """False if there is none."""
        if middle_of_drinkers(point) is None:
            gw.warn(f"There are no Greater Blood Drinkers near {point}. Going on")
            return False
        self.close_in(point)
        # All of it is for the kill
        until = gw.now() + CLOSE_IN_LIMIT
        while self.since(SHADOW_FORM) < SHADOW_FORM_EVERY and gw.now() < until:
            self.renew_shroud()
            self.close_in(point)
            gw.sleep_about(0.5)
            gw.agents.check_alive()
        self.renew_shadow_form(False)

        gw.skills.force_skill(WHIRLING_DEFENSE)
        # Not earlier, as the foes can kill the spirit
        gw.skills.use_skill(WINNOWING)
        for _ in range(36):
            if len(drinkers(NEARBY)) <= FEW:
                break
            self.stay_alive(True)
            gw.sleep_about(0.5)
            gw.agents.check_alive()
        if len(drinkers(NEARBY)) <= FEW:
            self.finish()
        gw.items.pick_up_items()
        gw.agents.check_alive()
        return True

    def close_in(self, point):
        middle = middle_of_drinkers(point)
        if middle is not None:
            gw.move.run_to(middle, ADJACENT, self.stay_alive, timeout=20)

    def finish(self):
        """Attacks the nearest foes that are nearly dead, one after the other."""
        until = gw.now() + FINISH_LIMIT
        target = None
        while gw.now() < until:
            target = target and gw.agents.agent(target)
            if target is None or target.is_dead or target.health <= 0:
                target = next((foe for foe in gw.agents.foes(EARSHOT) if foe.health > 0), None)
                if target is None or target.health >= NEARLY_DEAD:
                    return
            self.stay_alive(True)
            gw.agents.attack(target)
            gw.sleep_about(0.5)
            gw.agents.check_alive()
