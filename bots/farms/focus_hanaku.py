"""Kills Hanaku in Rhea's Crater with a scythe under Shadow Form, for his focus.

Ported from src/farms/FocusHanaku.au3 of BotsHub, by GitHub Copilot, Copyright 2026, Apache License 2.0. Changed: written in
Python for Rust4GW, without the log for finding mistakes. It waits until Shadow Form is cast before it walks on.
"""

import math

import gw
from gw import EARSHOT, SPIRIT

# The last one is the exit
WAY_OUT = [(-11120, -18760), (-11335, -19078), (-11194, -18352)]

HANAKU = 4029
RANGER = 3912

# The skills of the builds in the JSON file
DEADLY_PARADOX = 1
SHADOW_FORM = 2
SHROUD_OF_DISTRESS = 3
CRIPPLING_VICTORY = 4
REAP_IMPURITIES = 5
GRENTHS_AURA = 6
DEATHS_CHARGE = 7
CRITICAL_AGILITY = 8

MORGAHN = 1
INCOMING = 2

STAFF = 3
SCYTHE = 4

BEGIN = (-9980, -18074)
HEROES_BAIT = (-8380, -19180)
HEROES_BACK = (-10320, -18110)
HEROES_SAFE = (-5990, -15670)

HOLD = (-7240, -19860)
TO_HOLD = [(-9450, -18390), (-8750, -18920), (-8612, -18781), (-7958, -19276), (-7420, -19584), HOLD]
FORWARD = (-6320, -20010)
TO_FIGHT = [(-7123, -19855), (-6683, -20000), (-6920, -20683), (-6920, -20683)]
HANAKU_AT = (-6201, -21074)

# To the side of the way and ahead on it, to get past foes
SIDE_STEPS = [(220, 0), (420, 0)]
ARC = [(170, 230), (260, 430)]
# The original has none
WALK_LIMIT = 60

# Energy for Shadow Form and Deadly Paradox
RESERVE = 20
FIGHT_LIMIT = 5 * 60
# The first attack skill waits for the next Shadow Form, but not longer than this
FIRST_ATTACK_LIMIT = 3.5
# Deadly Paradox switches attack skills off at first
AFTER_DEADLY_PARADOX = 0.3
# For both attack skills. It is as low as in the original: the game refuses them until there is enough
FEWEST_ADRENALINE = 6
# Reap Impurities comes this long after Crippling Victory
REAP_EARLIEST = 0.7
REAP_LATEST = 1.9
TRY_AGAIN = 0.22
PULL_EVERY = 12


def run(gw):
    gw.travel.leave_outpost(WAY_OUT, "RHEAS_CRATER")
    Farmer().run()


def find_hanaku():
    return next((foe for foe in gw.agents.foes() if foe.model == HANAKU), None)


def is_hanaku_within(distance):
    hanaku = find_hanaku()
    return hanaku is not None and hanaku.distance_to(gw.agents.player()) <= distance


def attack_hanaku():
    target = find_hanaku() or gw.agents.target()
    if target is not None:
        gw.agents.change_target(target)
        gw.agents.attack(target)


def set_hero_behaviour():
    for hero in gw.party.heroes():
        gw.party.set_behaviour(hero.number, "guard")


def take_scythe():
    for _ in range(3):
        gw.party.change_weapon_set(SCYTHE)
        gw.sleep_about(0.06)


class Farmer:
    def __init__(self):
        # How often Shadow Form and Deadly Paradox were used together, and the last time
        self.shadow_forms = 0
        self.paradox_at = -math.inf
        self.pull_side = 1

    def run(self):
        gw.party.change_weapon_set(STAFF)
        gw.step(1, 5, "Drawing the guards away")
        self.must_move_to(BEGIN, 4)
        self.bait_with_heroes()
        gw.step(2, 5, "Going to Hanaku")
        self.use_shadow_form()
        gw.skills.use_skill(SHROUD_OF_DISTRESS)
        gw.sleep_about(0.08)
        self.run_faster()
        self.go_to_hold_spot()
        # The foes come together
        self.wait(2, HOLD)
        self.wait(2, HOLD)
        gw.step(3, 5, "Charging at Hanaku")
        self.charge()
        gw.step(4, 5, "Killing Hanaku")
        self.kill()
        gw.step(5, 5, "Picking up loot")
        self.pick_up_loot()

    # Staying alive

    def use_shadow_form(self):
        is_paradox_ready = gw.skills.is_recharged(DEADLY_PARADOX)
        gw.skills.use_skill_with(SHADOW_FORM, DEADLY_PARADOX, 0.5)
        if is_paradox_ready:
            self.paradox_at = gw.now()
            self.shadow_forms += 1

    def keep_up(self, others=True):
        """Shadow Form, and `others` if there is time for them."""
        if is_shadow_form_due():
            self.use_shadow_form()
            return
        if not others:
            return
        if gw.skills.is_recharged(SHROUD_OF_DISTRESS) and gw.skills.effect_time_left("SHROUD_OF_DISTRESS") <= 2.5:
            gw.skills.use_skill(SHROUD_OF_DISTRESS)
        me = gw.agents.player()
        if me.health < 0.9 and me.energy > 24 and gw.skills.is_recharged(GRENTHS_AURA) and not is_shadow_form_due():
            gw.skills.use_skill(GRENTHS_AURA)

    def wait(self, seconds, at):
        until = gw.now() + seconds
        while gw.now() < until:
            gw.agents.check_alive()
            self.keep_up()
            me = gw.agents.player()
            if not me.is_moving and me.distance_to(at) > 180:
                gw.move.start(at)
            gw.sleep(0.09)
        gw.agents.check_alive()

    # Walking

    def run_to(self, to):
        return gw.move.run_to(to, 25, self.keep_up, WALK_LIMIT)

    def must_move_to(self, to, attempts):
        if not self.move_to(to, attempts):
            raise gw.Error(f"did not get to {to}")

    def move_to(self, to, attempts):
        """False if something is still in the way in the end."""
        x, y = to
        for attempt in range(attempts):
            if self.run_to(to):
                return True
            self.run_to([(x + 180, y), (x - 180, y), (x, y + 180), (x, y - 180)][attempt % 4])
            gw.sleep_about(0.14)
        return self.get_past(to)

    def get_past(self, to):
        """Steps to the right and then to the left, each time straight at first and then in an arc."""
        ahead = direction(gw.agents.player().position, to)
        if ahead is None:
            return False
        right = (ahead[1], -ahead[0])
        for side in (1, -1):
            for steps, is_arc in ((SIDE_STEPS, False), (ARC, True)):
                me = gw.agents.player().position
                ahead = direction(me, to)
                if ahead is None:
                    break
                for beside, forward in steps:
                    self.run_to((
                        me.x + side * beside * right[0] + forward * ahead[0],
                        me.y + side * beside * right[1] + forward * ahead[1],
                    ))
                    gw.sleep_about(0.12)
                    if is_arc:
                        attack_hanaku()
                    if self.run_to(to):
                        return True
        gw.warn(f"Something is in the way to {to}")
        return False

    # Before the fight

    def bait_with_heroes(self):
        gw.party.flag_party(HEROES_BAIT)
        gw.sleep_about(5.6)
        for pause in (0.5, 3.8):
            gw.party.flag_party(HEROES_BACK)
            gw.sleep_about(pause)
        gw.sleep_about(2.2)
        gw.agents.check_alive()

    def run_faster(self):
        me = gw.agents.player()
        gw.party.flag_hero(MORGAHN, me)
        gw.party.set_behaviour(MORGAHN, "fight")
        for _ in range(4):
            gw.skills.start_hero_skill(MORGAHN, INCOMING, me)
            gw.sleep_about(0.12)
            if gw.skills.has_effect("INCOMING"):
                return
        gw.warn("Morgahn's \"Incoming!\" did not reach the player")

    def go_to_hold_spot(self):
        for point in TO_HOLD:
            self.must_move_to(point, 2)
        self.wait(2, HOLD)
        hanaku = find_hanaku()
        if hanaku is None:
            raise gw.Error("Hanaku is not there")
        if any(foe.model == RANGER for foe in gw.agents.foes(EARSHOT, hanaku)):
            raise gw.Error("a ranger stands beside Hanaku, which makes the fight too dangerous")
        if not self.move_to(FORWARD, 4):
            gw.warn("Going on without drawing the last ones out")
            return
        self.wait(4, FORWARD)
        self.must_move_to(HOLD, 3)

    def charge(self):
        # So that Shadow Form lasts through the beginning. Goes on without it, as the original
        until = gw.now() + 3
        while gw.skills.effect_time_left("SHADOW_FORM") < 15 and gw.now() < until:
            gw.agents.check_alive()
            self.keep_up()
            gw.sleep(0.09)
        take_scythe()

        has_charged = self.use_deaths_charge(2.2)
        for number, point in enumerate(TO_FIGHT):
            if is_hanaku_within(1450):
                break
            has_charged = self.use_deaths_charge(0.9) or has_charged
            if is_hanaku_within(1450):
                break
            if not self.move_to(point, 3):
                # Close to Hanaku his guards stand in the way
                is_near = number >= 2 and (
                    is_hanaku_within(SPIRIT) or self.move_to(HANAKU_AT, 2) and is_hanaku_within(SPIRIT)
                )
                if is_near:
                    break
                raise gw.Error(f"did not get to {point}")
            has_charged = self.use_deaths_charge(0.7) or has_charged

        attack_hanaku()
        if has_charged:
            set_hero_behaviour()
            for _ in range(2):
                gw.party.flag_hero(MORGAHN, HEROES_SAFE)
                gw.party.flag_party(HEROES_SAFE)
                gw.sleep_about(0.25)

    def use_deaths_charge(self, limit):
        until = gw.now() + limit
        while gw.now() < until:
            gw.agents.check_alive()
            if not gw.skills.is_recharged(DEATHS_CHARGE):
                return True
            hanaku = find_hanaku()
            if hanaku is not None:
                gw.agents.change_target(hanaku)
                gw.skills.use_skill(DEATHS_CHARGE, hanaku)
            gw.sleep_about(0.13)
        return not gw.skills.is_recharged(DEATHS_CHARGE)

    # The fight

    def kill(self):
        if find_hanaku() is None:
            raise gw.Error("Hanaku is not there")
        take_scythe()
        for skill in (GRENTHS_AURA, CRITICAL_AGILITY):
            gw.skills.use_skill(skill)
            gw.sleep_about(0.08)

        start = pulled_at = agility_at = weapon_at = crippled_at = tried_at = gw.now()
        shadow_forms = self.shadow_forms
        is_reap_next = False
        while gw.now() - start < FIGHT_LIMIT:
            gw.agents.check_alive()
            hanaku = find_hanaku()
            if hanaku is None:
                return
            if not is_reap_next and gw.now() - pulled_at > PULL_EVERY:
                self.pull(hanaku)
                pulled_at = gw.now()

            gw.agents.change_target(hanaku)
            if gw.now() - weapon_at > 0.65:
                gw.party.change_weapon_set(SCYTHE)
                weapon_at = gw.now()
            gw.agents.attack(hanaku)
            self.keep_up(not is_reap_next)

            has_waited = self.shadow_forms > shadow_forms or gw.now() - start >= FIRST_ATTACK_LIMIT
            is_blocked = is_shadow_form_due() or gw.now() - self.paradox_at < AFTER_DEADLY_PARADOX
            if not has_waited or not is_reap_next and is_blocked:
                gw.sleep(0.09)
                continue

            if not is_reap_next:
                if gw.now() - tried_at > TRY_AGAIN:
                    is_reap_next = self.use_attack(CRIPPLING_VICTORY, hanaku)
                    if not is_reap_next:
                        gw.sleep(0.07)
                        is_reap_next = self.use_attack(CRIPPLING_VICTORY, hanaku)
                    tried_at = crippled_at = gw.now()
            elif gw.now() - crippled_at > REAP_LATEST:
                is_reap_next = False
            elif gw.now() - crippled_at >= REAP_EARLIEST and gw.now() - tried_at > TRY_AGAIN:
                is_reap_next = not self.use_attack(REAP_IMPURITIES, hanaku)
                tried_at = gw.now()

            if not is_reap_next and gw.skills.is_recharged(GRENTHS_AURA) and gw.agents.player().energy > 24:
                gw.skills.use_skill(GRENTHS_AURA)
                gw.sleep(0.08)
                continue
            if not is_reap_next and gw.now() - agility_at > 3.5:
                if (
                    gw.skills.effect_time_left("CRITICAL_AGILITY") <= 0.5
                    and gw.skills.is_recharged(CRITICAL_AGILITY)
                    and gw.agents.player().energy > 22
                ):
                    gw.skills.use_skill(CRITICAL_AGILITY)
                agility_at = gw.now()
            gw.sleep(0.09)
        raise gw.Error("Hanaku still lives, but the time is over")

    def use_attack(self, skill, target):
        """Whether the skill was seen to begin: attacks take long, and Shadow Form must not wait for them."""
        before = gw.skills.skillbar()[skill - 1]
        if before.adrenaline < FEWEST_ADRENALINE or not gw.skills.start_skill(skill, target):
            return False
        until = gw.now() + 1.1
        while gw.now() < until:
            now = gw.skills.skillbar()[skill - 1]
            if now.adrenaline < before.adrenaline or not now.is_recharged:
                return True
            if gw.agents.player().skill == before.skill:
                return True
            gw.sleep(0.015)
        return False

    def pull(self, hanaku):
        """Runs past Hanaku and back, so that those behind the player come together around him."""
        ahead = direction(gw.agents.player().position, hanaku.position)
        if ahead is None:
            return
        beside = 180 * self.pull_side
        self.pull_side = -self.pull_side
        gw.move.start((
            hanaku.position.x + ahead[0] * 300 - ahead[1] * beside,
            hanaku.position.y + ahead[1] * 300 + ahead[0] * beside,
        ))
        until = gw.now() + 0.75
        while gw.now() < until:
            gw.agents.check_alive()
            self.keep_up()
            gw.sleep(0.05)
        attack_hanaku()

    def pick_up_loot(self):
        # The original looks at once. What a foe drops can come a moment later
        until = gw.now() + 1
        while not is_loot_near() and gw.now() < until:
            gw.sleep(0.1)
        gw.agents.check_alive()
        if not is_loot_near():
            gw.info("Hanaku dropped nothing")
            return
        for _ in range(5):
            # Something can stand in the way for a moment
            gw.items.pick_up_items(SPIRIT)
            gw.sleep_about(0.15)
        gw.agents.check_alive()


def is_shadow_form_due():
    return gw.skills.is_recharged(SHADOW_FORM) and gw.agents.player().energy >= RESERVE


def is_loot_near():
    me = gw.agents.player()
    return any(item.distance_to(me) <= 650 for item in gw.items.on_ground())


def direction(start, to):
    """From one point to another, 1 long. None if they are the same."""
    x, y = start
    to_x, to_y = to
    distance = math.dist((x, y), (to_x, to_y))
    return None if distance < 1 else ((to_x - x) / distance, (to_y - y) / distance)
