"""Gathers the abyssals and the rangers at the Tower of Courage and kills them with Whirling Defense, for obsidian shards.

Ported from src/farms/FoWTowerOfCourage.au3 of BotsHub, by Zaishen, RiflemanX and Monk Reborn, with Gahais, Copyright 2025
caustic-kronos, Apache License 2.0. Changed: written in Python for Rust4GW. It waits until each skill is cast before it walks
on.
"""

import gw
from gw import EARSHOT, SPELLCAST
from realm import FISSURE, enter

# The skills of the builds in the JSON file
SHROUD_OF_DISTRESS = 1
I_AM_UNSTOPPABLE = 2
# The original calls it Unseen Fury, but this is what its build has
LIGHTNING_REFLEXES = 3
HEART_OF_SHADOW = 4
DEATHS_CHARGE = 5
DWARVEN_STABILITY = 6
WHIRLING_DEFENSE = 7
MENTAL_BLOCK = 8

OGDEN = 1
DIVINE_SPIRIT = 1
BLESSED_AURA = 2
SPELL_BREAKER = 6

MORGAHN = 2
VOCAL_WAS_SOGOLON = 1
INCOMING = 2
ENDURING_HARMONY = 5
BRACE_YOURSELF = 6
STAND_YOUR_GROUND = 7
BLADETURN_REFRAIN = 8

HEROES_AT = (-23300, -1300)
ABYSSAL = 2861
RANGERS_AT = (-14275, -1900)

BUFFS_EVERY = 30
# Mental Block is saved for the foes
MENTAL_BLOCK_AFTER = 20
# Points of health below which Heart of Shadow is used
FEW_POINTS = 100
WALK_LIMIT = 2 * 60
KILL_LIMIT = 30
# Whirling Defense is recharged by then
RANGERS_AFTER = 60
# The original has no limit for this
WHIRLING_LIMIT = 60


def run(gw):
    play()


def play(with_scroll=False):
    gw.step(1, 5, "Entering the Fissure of Woe")
    enter(FISSURE, with_scroll)
    Farmer().run()


class Farmer:
    def __init__(self):
        self.began = gw.now()
        self.buffs_at = None

    def run(self):
        gw.step(2, 5, "Gathering the abyssals")
        use_hero_skills()
        self.go_along([(-21100, -2400), (-17500, -2800)])
        gw.skills.use_skill(MENTAL_BLOCK)
        self.go_along([(-16500, -3100)])
        gw.skills.use_skill(LIGHTNING_REFLEXES)
        self.go_along([(-15250, -3600), (-14450, -3500), (-14150, -2950), (-13600, -1800)])
        gw.skills.use_skill(WHIRLING_DEFENSE)
        whirling_at = gw.now()
        self.go_along([(-14200, -700), (-14650, -200)])

        gw.step(3, 5, "Killing the abyssals")
        self.kill(lambda: [foe for foe in gw.agents.foes(EARSHOT) if foe.model == ABYSSAL])
        self.pick_up_loot()
        gw.sleep_about(0.5)

        gw.step(4, 5, "Gathering the rangers")
        self.go_along([(-14200, -700), (-13600, -1800), (-14750, -2800)])
        gw.sleep_about(2)
        self.go_along([(-15150, -2950)])
        gw.wait_until("the rangers", RANGERS_AFTER + 1, lambda: gw.now() - whirling_at >= RANGERS_AFTER, alive=True)

        gw.step(5, 5, "Killing the rangers")
        self.charge()
        self.kill(lambda: gw.agents.foes(EARSHOT))
        self.pick_up_loot()

    # Staying alive

    def keep_up(self):
        me = gw.agents.player()
        if me.health_points is not None and me.health_points < FEW_POINTS and me.energy >= 5:
            foes = gw.agents.foes(SPELLCAST)
            if foes:
                gw.skills.use_skill(HEART_OF_SHADOW, foes[0])

        if self.buffs_at is None or gw.now() - self.buffs_at > BUFFS_EVERY:
            # One after the other, so that nothing interrupts them
            gw.skills.use_skill(I_AM_UNSTOPPABLE)
            if gw.agents.player().is_knocked_down:
                gw.sleep(1.75)
            gw.sleep(0.25)
            gw.skills.use_skill(DWARVEN_STABILITY)
            gw.sleep(0.25)
            if gw.now() - self.began > MENTAL_BLOCK_AFTER and not gw.skills.has_effect("MENTAL_BLOCK"):
                gw.skills.use_skill(MENTAL_BLOCK)
            self.buffs_at = gw.now()

        if gw.skills.is_recharged(SHROUD_OF_DISTRESS):
            gw.sleep(0.25)
            gw.skills.use_skill(SHROUD_OF_DISTRESS)

    # Walking and killing

    def go_along(self, points):
        for point in points:
            self.keep_up()
            has_arrived = gw.move.run_through(
                point, self.keep_up, HEART_OF_SHADOW, WALK_LIMIT, spread=25, charge_with=DEATHS_CHARGE
            )
            if not has_arrived:
                raise gw.Error(f"did not get to {point}")

    def charge(self):
        middle = gw.agents.middle_of_foes(RANGERS_AT, EARSHOT)
        target = middle and next(iter(gw.agents.foes(around=middle)), None)
        if target is None:
            raise gw.Error("there are no rangers")
        self.keep_up()
        gw.move.run_to((-14550, -2700))
        gw.skills.force_skill(DEATHS_CHARGE, target)
        gw.sleep_about(0.1)

        until = gw.now() + WHIRLING_LIMIT
        while not gw.skills.is_recharged(WHIRLING_DEFENSE):
            if gw.now() > until:
                raise gw.Error("Whirling Defense was not recharged in time")
            self.keep_up()
            gw.move.start(middle)
            gw.sleep_about(0.5)
            gw.agents.check_alive()
        gw.move.start(middle)
        gw.skills.use_skill(WHIRLING_DEFENSE)

    def kill(self, find):
        """Goes on in the end with those that are still there."""
        until = gw.now() + KILL_LIMIT
        while (foes := find()) and gw.now() <= until:
            self.keep_up()
            gw.sleep(0.5)
            gw.agents.check_alive()
            # The last two can be finished by hand
            if len(foes) <= 2:
                nearest = gw.agents.foes(SPELLCAST)
                if nearest and nearest[0].health < 0.3:
                    gw.agents.attack(nearest[0])
        gw.sleep(0.5)

    def pick_up_loot(self):
        gw.agents.check_alive()
        gw.items.pick_up_items(while_walking=self.keep_up)
        gw.agents.check_alive()


def use_hero_skills():
    me = gw.agents.player()
    gw.party.flag_party(HEROES_AT)
    gw.sleep_about(1.2)
    gw.skills.start_hero_skill(OGDEN, DIVINE_SPIRIT)
    gw.skills.start_hero_skill(MORGAHN, VOCAL_WAS_SOGOLON)
    gw.sleep_about(1.2)
    gw.skills.start_hero_skill(MORGAHN, ENDURING_HARMONY, me)
    gw.sleep_about(2.4)
    # On himself first: it makes Spell Breaker on the player last 20 % longer
    gw.skills.start_hero_skill(OGDEN, BLESSED_AURA)
    gw.sleep_about(2.5)
    gw.skills.start_hero_skill(OGDEN, SPELL_BREAKER, me)
    gw.skills.start_hero_skill(MORGAHN, BRACE_YOURSELF, me)
    gw.sleep_about(1.2)
    gw.skills.start_hero_skill(MORGAHN, STAND_YOUR_GROUND)
    gw.sleep_about(0.05)
    gw.skills.start_hero_skill(MORGAHN, INCOMING)
    gw.sleep_about(0.05)
    gw.skills.start_hero_skill(MORGAHN, BLADETURN_REFRAIN, me)
