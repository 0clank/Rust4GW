"""Gathers three groups of wardens in Arborstone and kills them with Whirlwind Attack, under enchantments.

Ported from src/farms/Warden.au3 of BotsHub, by GitHub Copilot, Copyright 2026, Apache License 2.0. Changed: written in
Python for Rust4GW, without the log for finding mistakes. Protective Spirit is used again if it did not work or was taken
away. It waits until each skill is done, as walking on would end it. An enchantment that would end during a skill of the fight is
renewed before that skill.
"""

import math

import gw

WAY_OUT = [(5600, 7000), (5994, 7232)]

# The skills of the builds in the JSON file
PROTECTIVE_SPIRIT = 1
SHIELD_OF_ABSORPTION = 2
SHIELDING_HANDS = 3
EBON_BATTLE_STANDARD = 4
HUNDRED_BLADES = 5
I_AM_UNSTOPPABLE = 6
WHIRLWIND_ATTACK = 7
BALTHAZARS_SPIRIT = 8

HERO = 1
INCOMING = 2
ENDURING_HARMONY = 4
HERO_AT = (9530, -19900)

# How long the enchantments last, and how much earlier the next one is used
PROTECTIVE_SPIRIT_LASTS = 22.8
PROTECTIVE_SPIRIT_EARLIER = 1
SHIELD_LASTS = {SHIELD_OF_ABSORPTION: 7.2, SHIELDING_HANDS: 9.6}
SHIELD_EARLIER = 1.9
SHIELD_LATE = 0.35
# How long a skill of the fight lets no enchantment begin: a second for the cast, and 0.75 after it
SKILL_TAKES = 1.75
# Protective Spirit is over quickly and costs much energy, so it is not used more than this much earlier
SPIRIT_AHEAD = 0.75
# For Whirlwind Attack
FULL_ADRENALINE = 130
# A skill begins this soon, even right after another one, and is over by then
CASTING_BEGINS = 1
CASTING_LIMIT = 2.5

FIRST_GROUPS = (10933, -16717)
FEW_WARDENS = 4
FIRST_GROUPS_LIMIT = 18
# Steps to and fro, so that the first groups do not close in while the third one comes
STEP_EVERY = 0.85
STEPS_BACK = [(10820, -16520), (10480, -16860)]
STEPS_BACK_FOR = 2.8
STEPS_WAITING = [(11180, -16260), (10540, -16720)]
THIRD_GROUP_LIMIT = 12

BREAK_OUT = (11240, -16240)
OTHER_WAYS_OUT = [(11040, -16680), (11460, -16510), (11280, -15980)]
KILL_AT = (12558, -15160)
MOVE_LIMIT = 45
FIGHT_LIMIT = 105


def run(gw):
    gw.travel.leave_outpost(WAY_OUT, "ARBORSTONE_EXPLORABLE")
    gw.items.use_consumables()
    warden = Defense()
    gw.step(1, 5, "Going to the wardens")
    boost()
    use_balthazars_spirit()
    warden.go_to(FIRST_GROUPS, 55, needs_wardens=False)
    warden.wait_for_first_groups()
    gw.step(2, 5, "Waiting for the third group")
    warden.begin()
    warden.wait_for_third_group()
    gw.step(3, 5, "Drawing them together")
    warden.break_out()
    warden.go_to(KILL_AT)
    warden.go_to((13895, -14531))
    warden.go_to((12806, -14954))
    warden.wait_at_kill_spot()
    warden.renew_shield()
    gw.step(4, 5, "Killing the wardens")
    warden.strike()
    warden.fight()
    gw.step(5, 5, "Picking up loot")
    gw.sleep_about(0.5)
    gw.items.pick_up_items()
    gw.agents.check_alive()


def boost():
    gw.party.unflag_hero(HERO)
    gw.party.flag_hero(HERO, HERO_AT)
    gw.sleep_about(0.18)
    me = gw.agents.player()
    gw.skills.start_hero_skill(HERO, ENDURING_HARMONY, me)
    gw.sleep_about(0.26)
    gw.skills.start_hero_skill(HERO, INCOMING, me)
    gw.sleep_about(0.3)


def use_balthazars_spirit():
    for _ in range(4):
        gw.agents.check_alive()
        if gw.skills.use_skill(BALTHAZARS_SPIRIT):
            gw.sleep_about(0.22)
        if gw.skills.has_effect("BALTHAZARS_SPIRIT"):
            return
        gw.sleep_about(0.14)
    raise gw.Error("Balthazar's Spirit did not work")


def awake_wardens(distance):
    """The nearest first. Those that stand there and have noticed nobody do not count, as in the original."""
    foes = gw.agents.foes(distance)
    return [foe for foe in foes if foe.is_fighting or foe.is_moving or foe.is_casting]


class Defense:
    """Keeps the enchantments up during everything else. It only does so once `begin` was called."""

    def __init__(self):
        self.is_on = False
        self.spirit_at = 0
        self.shield = SHIELD_OF_ABSORPTION
        self.shield_at = 0

    def begin(self):
        gw.skills.use_skill(PROTECTIVE_SPIRIT)
        self.spirit_at = gw.now()
        gw.sleep_about(0.12)
        gw.skills.use_skill(SHIELD_OF_ABSORPTION)
        self.shield_at = gw.now()
        gw.sleep_about(0.12)
        gw.skills.use_skill(I_AM_UNSTOPPABLE)
        gw.sleep_about(0.12)
        self.is_on = True

    def keep_up(self, ahead=0):
        """`ahead`: so long nothing can be renewed after this."""
        gw.agents.check_alive()
        if not self.is_on:
            return
        gw.skills.start_skill(I_AM_UNSTOPPABLE)

        # The original only looks at the time
        earlier = PROTECTIVE_SPIRIT_EARLIER + min(ahead, SPIRIT_AHEAD)
        is_old = gw.now() - self.spirit_at >= PROTECTIVE_SPIRIT_LASTS - earlier
        if is_old or not gw.skills.has_effect("PROTECTIVE_SPIRIT"):
            self.use_spirit()

        # The two shields in turns, each a little before the other one ends
        since = gw.now() - self.shield_at
        lasts = SHIELD_LASTS[self.shield]
        if since >= lasts - SHIELD_EARLIER - ahead and self.use_shield(self.other_shield()):
            return
        if since >= lasts + SHIELD_LATE and self.use_shield(self.shield):
            return
        if not has_shield():
            self.use_shield(SHIELD_OF_ABSORPTION) or self.use_shield(SHIELDING_HANDS)

    def other_shield(self):
        return SHIELDING_HANDS if self.shield == SHIELD_OF_ABSORPTION else SHIELD_OF_ABSORPTION

    def cast(self, skill, target=None):
        """Waits until the cast is over. The original goes on to walk and attack, and so can end its own cast."""
        if not gw.skills.start_skill(skill, target):
            return False
        start = gw.now()
        has_begun = False
        while gw.now() - start < CASTING_LIMIT and gw.skills.is_recharged(skill):
            is_casting = gw.agents.player().is_casting
            has_begun = has_begun or is_casting
            if not is_casting and (has_begun or gw.now() - start >= CASTING_BEGINS):
                break
            self.sleep(0.015)
        return True

    def use_spirit(self):
        if self.cast(PROTECTIVE_SPIRIT):
            self.spirit_at = gw.now()

    def use_shield(self, skill):
        if not self.cast(skill):
            return False
        self.shield = skill
        self.shield_at = gw.now()
        gw.skills.start_skill(I_AM_UNSTOPPABLE)
        return True

    def sleep(self, seconds):
        """Uses "I Am Unstoppable!" as soon as it is recharged, also in here."""
        until = gw.now() + seconds
        while gw.now() < until:
            if self.is_on:
                gw.skills.start_skill(I_AM_UNSTOPPABLE)
            gw.sleep(0.015)

    # Walking

    def go_to(self, to, limit=MOVE_LIMIT, needs_wardens=True):
        if not self.get_to(to, limit, needs_wardens):
            raise gw.Error(f"did not get to {to}")

    def get_to(self, to, limit, needs_wardens=False):
        """False if it takes too long."""
        start = progress_at = moved_at = gw.now()
        last = math.inf
        attempts = 0
        gw.move.start(to)
        while (distance := gw.agents.player().distance_to(to)) > 220:
            gw.agents.check_alive()
            if gw.now() - start > limit:
                if attempts >= 4:
                    return False
                attempts += 1
                self.get_free(to)
                start = progress_at = gw.now()
                continue

            self.keep_up()
            if distance < last - 35:
                progress_at = gw.now()
                attempts = 0
            last = distance
            if gw.now() - progress_at > 1.7 and attempts < 5:
                attempts += 1
                self.get_free(to)
                progress_at = gw.now()
                continue
            if gw.now() - moved_at > 1.3:
                gw.move.start(to)
                moved_at = gw.now()
            if needs_wardens and gw.now() - start > 7 and not awake_wardens(1250):
                raise gw.Error("the wardens did not follow")
            gw.sleep_about(0.12)
        return True

    def get_free(self, to):
        """Goes to the right, to the left and straight on, to get through wardens that stand in the way."""
        self.keep_up()
        me = gw.agents.player().position
        distance = me.distance_to(to)
        if distance < 1:
            return
        ahead_x, ahead_y = (to[0] - me.x) / distance, (to[1] - me.y) / distance

        def beside(right, ahead):
            return (me.x + ahead_y * right + ahead_x * ahead, me.y - ahead_x * right + ahead_y * ahead)

        for point, pause in [(beside(240, 130), 0.2), (beside(-220, 240), 0.2), (beside(0, 340), 0.22), (to, 0.18)]:
            gw.move.start(point)
            gw.sleep(pause)

    def break_out(self):
        self.go_to((10380, -16980), 5, needs_wardens=False)
        if not self.get_to(BREAK_OUT, 6) and not any(self.get_to(way, 5.2) for way in OTHER_WAYS_OUT):
            raise gw.Error("did not get out from between the wardens")
        self.go_to((12244, -15386), 6, needs_wardens=False)

    # Gathering

    def wait_for_first_groups(self):
        """Goes on in the end with those that have come."""
        until = gw.now() + FIRST_GROUPS_LIMIT
        while len(awake_wardens(1200)) < FEW_WARDENS and gw.now() < until:
            self.keep_up()
            self.sleep(0.12)

    def wait_for_third_group(self):
        start = gw.now()
        at_first = len(awake_wardens(1300))
        steps = 0
        stepped_at = -math.inf
        looks = 0
        while (since := gw.now() - start) < THIRD_GROUP_LIMIT:
            self.keep_up()
            is_waiting = since >= STEPS_BACK_FOR
            if is_waiting:
                # It is there if this many more were seen three times in a row
                looks = looks + 1 if len(awake_wardens(1300)) >= at_first + 2 else 0
                if looks >= 3:
                    return
            if gw.now() - stepped_at >= STEP_EVERY:
                gw.move.start((STEPS_WAITING if is_waiting else STEPS_BACK)[steps % 2])
                steps += 1
                stepped_at = gw.now()
            self.sleep(0.11)
        gw.info("The third group did not come")

    def wait_at_kill_spot(self):
        """Until the first warden stands beside the player."""
        until = gw.now() + 9
        moved_at = -math.inf
        has_arrived = False
        while gw.now() < until:
            self.keep_up()
            me = gw.agents.player()
            has_arrived = has_arrived or me.distance_to(KILL_AT) <= 180
            if has_arrived and awake_wardens(230):
                return
            if gw.now() - moved_at >= (0.65 if has_arrived else 0.45):
                gw.move.start(KILL_AT)
                moved_at = gw.now()
            self.sleep(0.11 if has_arrived else 0.1)
        raise gw.Error("no warden came close")

    def renew_shield(self):
        """The strike begins only under both kinds of enchantments."""
        until = gw.now() + 2.8
        while gw.now() < until:
            self.keep_up()
            left = gw.skills.effect_time_left("PROTECTIVE_SPIRIT")
            if gw.now() - self.shield_at <= 0.55 or left > 1.4 and has_shield():
                return
            if left <= 1.4:
                self.use_spirit()
            if self.use_shield(self.other_shield()) or self.use_shield(self.shield):
                self.sleep(0.04)
                return
            self.sleep(0.04)
        if not is_covered():
            raise gw.Error("the enchantments could not be renewed")

    # Killing

    def strike(self):
        target = next(iter(awake_wardens(gw.COMPASS)), None)
        if target is None:
            raise gw.Error("there are no wardens")
        gw.agents.change_target(target)
        self.keep_up(SKILL_TAKES)
        for skill, on in [(EBON_BATTLE_STANDARD, None), (HUNDRED_BLADES, None), (WHIRLWIND_ATTACK, target)]:
            if not is_covered():
                return
            if skill != WHIRLWIND_ATTACK or has_full_adrenaline():
                self.cast(skill, on)
            self.keep_up(SKILL_TAKES)
            self.sleep(0.07)

    def fight(self):
        until = gw.now() + FIGHT_LIMIT
        while wardens := awake_wardens(1350):
            if gw.now() > until:
                raise gw.Error("some wardens still live, but the time is over")
            target = wardens[0]
            self.keep_up(SKILL_TAKES)
            gw.agents.change_target(target)
            # Nothing else while an enchantment is missing
            if is_covered() and has_full_adrenaline() and self.cast(WHIRLWIND_ATTACK, target):
                # Attacking now could end it
                continue
            if is_covered():
                self.cast(HUNDRED_BLADES)
                self.keep_up()
            gw.agents.attack(target)
            self.sleep(0.12 if is_covered() else 0.09)
        gw.agents.check_alive()


def has_shield():
    return gw.skills.has_effect("SHIELD_OF_ABSORPTION") or gw.skills.has_effect("SHIELDING_HANDS")


def is_covered():
    return gw.skills.has_effect("PROTECTIVE_SPIRIT") and has_shield()


def has_full_adrenaline():
    return gw.skills.skillbar()[WHIRLWIND_ATTACK - 1].adrenaline >= FULL_ADRENALINE
