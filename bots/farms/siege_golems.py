"""Pulls the siege golems of Talus Chute together and kills them with Shield of Judgment and its echo.

Ported from src/farms/SiegeGolems.au3 of BotsHub, Copyright 2025 caustic-kronos, Apache License 2.0. Changed: written in
Python for Rust4GW.
"""

import gw
from gw import AREA, EARSHOT, LONGBOW, SPELLCAST, SPIRIT

WAY_OUT = [(-23036, -5425), (-23186, -5575)]
WAY_BACK = [(22889, -11737), (23239, -11387)]

TO_THE_CAST = [
    (22513, -11978),
    (22197, -12282),
    (21898, -12530),
    (21594, -12766),
    (21280, -12994),
    (20949, -13189),
    (20578, -13285),
    (20138, -13172),
    (19898, -12795),
    (19720, -12449),
    (19529, -12030),
    (19402, -11667),
    (19286, -11295),
    (19175, -10923),
    (19067, -10556),
    (18955, -10171),
    (18847, -9801),
    (18740, -9433),
    (18632, -9060),
    (18523, -8687),
]
TO_THE_GOLEMS = [
    (18225, -8421),
    (17864, -8285),
    (17477, -8265),
    (17091, -8282),
    (16700, -8306),
    (16310, -8328),
    (15922, -8339),
    (15529, -8331),
    (15141, -8289),
    (14711, -8155),
    (14272, -8050),
    (14141, -7675),
    (14434, -7333),
    (14805, -7220),
    (15186, -7122),
    (15563, -7030),
    (15898, -6840),
    (16203, -6589),
    (16394, -6214),
    (16547, -5851),
    (16721, -5500),
    (16811, -5398),
]
# First to the west for the group there, then north to the last one
TO_THE_LAST_GROUP = [
    (16330, -5353),
    (16500, -5200),
    (16693, -5025),
    (17031, -4607),
    (17336, -3947),
    (17602, -3244),
    (17635, -2889),
    (17771, -2394),
    (18048, -1671),
    (18969, -1219),
    (19130, -1170),
    (19114, -1002),
    (19939, -832),
    (20416, -673),
    (20632, -532),
    (20823, -544),
    (21089, -390),
    (21225, -149),
    (21324, 36),
]

# The skills of the build in the JSON file
PROTECTIVE_SPIRIT = 1
SHIELD_OF_ABSORPTION = 2
SHIELD_OF_JUDGMENT = 3
ARCANE_ECHO = 4
MANTRA_OF_RESOLVE = 5
I_AM_UNSTOPPABLE = 6
BLESSED_AURA = 7
BALTHAZARS_SPIRIT = 8
# ID_SHIELD_OF_JUDGMENT in GWA2_ID_Skills.au3
SHIELD_OF_JUDGMENT_ID = 262

OGDEN = 1
SPELL_BREAKER = 1
MORGAHN = 2
ENDURING_HARMONY = 1
MAKE_HASTE = 2

WEAPON_SET = 2
ICE_IMP = 2584
# Foes this close belong to the fight
FIGHT_RANGE = EARSHOT + 400
FIGHT_LIMIT = 4 * 60
# The original looks at this only between two points
WAY_LIMIT = 8 * 60
CLOSE_ENOUGH = 120

# After how many seconds something is used again
PROTECTION_LASTS = 11
MANTRA_LASTS = 18
UNSTOPPABLE_LASTS = 18
# The copy is there for 20 seconds
ECHO_DELAY = 19
# How long it goes on expecting interrupts after one
INTERRUPT_MEMORY = 30
# Against more foes than this, standing still does not help
HOLD_MAX_FOES = 8
PROTECTION_WAIT = 2.5
LOOT_PAUSE = 60
# 3 items, with 3.4 seconds for each
LOOT_LIMIT = 10


def run(gw):
    gw.travel.leave_outpost(WAY_OUT, "TALUS_CHUTE", WAY_BACK)
    gw.sleep_about(0.5)
    gw.party.change_weapon_set(WEAPON_SET)
    monk = Monk()
    gw.step(1, 5, "Running to the bridge")
    monk.enchant()
    monk.walk_until_foes(TO_THE_CAST)
    gw.step(2, 5, "Running to the golems")
    monk.prepare()
    monk.looks_for_foes = True
    monk.walk(TO_THE_GOLEMS)
    gw.step(3, 5, "Pulling the last group")
    monk.spikes = True
    monk.walk(TO_THE_LAST_GROUP)
    monk.looks_for_foes = monk.spikes = False
    gw.step(4, 5, "Killing the golems")
    monk.fight()
    gw.step(5, 5, "Picking up loot")
    monk.pick_up_loot()


def is_ready(skill):
    return gw.skills.is_recharged(skill)


def energy():
    return gw.agents.player().energy


class Enough(Exception):
    """There is no more time for loot."""


class Monk:
    """Keeps the protection of the player up, and kills. Somebody has to call `keep_up` all the time."""

    def __init__(self):
        self.began = gw.now()
        # When a skill was used last
        self.used = {}
        self.looked_for_loot = self.was_interrupted = float("-inf")
        # Protective Spirit and Shield of Absorption are kept up
        self.protects = False
        self.expects_interrupts = False
        # The fight begins as soon as foes are near
        self.looks_for_foes = False
        self.spikes = False
        self.fights = False
        self.is_looting = False

    def since(self, skill):
        return gw.now() - self.used.get(skill, float("-inf"))

    def begin(self, skill, target=None):
        """Starts to use a skill, and says whether it began. A step before that would break it off."""
        gw.skills.start_skill(skill, target)
        # The one before it may keep the player busy for 0.75 seconds
        until = gw.now() + 1
        while gw.now() < until:
            gw.sleep(0.05)
            if gw.agents.player().is_casting or not is_ready(skill):
                return True
        return False

    def enchant(self):
        for skill, name in [(BALTHAZARS_SPIRIT, "BALTHAZARS_SPIRIT"), (BLESSED_AURA, "BLESSED_AURA")]:
            if not gw.skills.has_effect(name):
                gw.skills.use_skill(skill)
            gw.sleep_about(0.25)

    def prepare(self):
        gw.party.call_all_back()
        gw.sleep_about(0.25)
        me = gw.agents.player()
        gw.skills.start_hero_skill(MORGAHN, ENDURING_HARMONY, me)
        gw.sleep_about(0.15)
        gw.skills.start_hero_skill(MORGAHN, MAKE_HASTE, me)
        gw.sleep_about(0.15)
        gw.skills.start_hero_skill(OGDEN, SPELL_BREAKER, me)
        gw.sleep_about(0.5)
        gw.skills.use_skill(PROTECTIVE_SPIRIT)
        gw.skills.use_skill(SHIELD_OF_ABSORPTION)
        # They do not count as used here, as in the original, so both come again as soon as they are recharged
        self.protects = self.expects_interrupts = True
        self.looked_for_loot = gw.now()

    def walk_until_foes(self, path):
        for point in path:
            # Ice imps can be on the bridge. Then it stays out of their range
            if gw.agents.foes_in_range(LONGBOW, point) > 0:
                gw.info("There are foes on the way already")
                return
            self.walk_to(point)

    def walk(self, path):
        for point in path:
            self.walk_to(point)

    def walk_to(self, point):
        blocked = 0
        direction = 0
        moved = gw.now()
        while gw.agents.player().distance_to(point) > CLOSE_ENOUGH:
            self.keep_up()
            gw.agents.check_alive()
            if gw.now() - self.began > WAY_LIMIT:
                raise gw.Error(f"did not get to {point} in time")
            me = gw.agents.player()
            # A step breaks off a spell
            waits = me.is_casting or me.is_knocked_down or self.holds_still()
            if waits or self.needs_protection() and gw.now() - moved < PROTECTION_WAIT:
                gw.sleep(0.06)
                continue
            moved = gw.now()
            gw.move.start(point)
            gw.sleep(0.1)
            if gw.agents.player().is_moving:
                blocked = 0
                continue
            blocked += 1
            if blocked > 6:
                gw.move.start(gw.Position(*point).towards(direction * 0.785, 1.5 * AREA))
                direction += 1
                blocked = 0
                gw.sleep(0.6)

    def holds_still(self):
        """Water Trident knocks down whoever moves, so it waits for "I Am Unstoppable!" if there are few foes."""
        if self.since(I_AM_UNSTOPPABLE) <= UNSTOPPABLE_LASTS or is_ready(I_AM_UNSTOPPABLE):
            return False
        return gw.agents.foes_in_range(LONGBOW) <= HOLD_MAX_FOES

    def needs_protection(self):
        """Nothing can be cast while knocked down, so it stands still a moment before."""
        if not self.protects:
            return False
        if self.since(PROTECTIVE_SPIRIT) >= PROTECTION_LASTS - 1:
            return True
        return is_ready(SHIELD_OF_ABSORPTION) and energy() >= 5

    def keep_up(self):
        me = gw.agents.player()
        if me.is_dead or me.is_casting or me.is_knocked_down:
            return
        if self.looks_for_foes and not self.fights and gw.agents.foes_in_range(LONGBOW) > 0:
            self.begin_fight()
            return
        if self.protects and self.renew_protection():
            return
        for skill, name in [(BLESSED_AURA, "BLESSED_AURA"), (BALTHAZARS_SPIRIT, "BALTHAZARS_SPIRIT")]:
            if not gw.skills.has_effect(name) and is_ready(skill):
                self.begin(skill)
                return
        if self.looks_for_foes or self.fights:
            self.become_unstoppable()
        self.renew_mantra()
        if self.spikes or self.fights:
            self.spike()
        if self.protects and not self.is_looting and gw.now() - self.looked_for_loot >= LOOT_PAUSE:
            self.pick_up_on_the_way()

    def renew_protection(self):
        """Whether it was time for one of them. Shield of Absorption comes first: it recharges just before it ends."""
        if is_ready(SHIELD_OF_ABSORPTION) and energy() >= 5:
            self.protect_with(SHIELD_OF_ABSORPTION)
            return True
        has_ended = not gw.skills.has_effect("PROTECTIVE_SPIRIT") or self.since(PROTECTIVE_SPIRIT) >= PROTECTION_LASTS
        if has_ended and is_ready(PROTECTIVE_SPIRIT) and energy() >= 15:
            self.protect_with(PROTECTIVE_SPIRIT)
            return True
        return False

    def protect_with(self, skill):
        if self.begin(skill):
            self.used[skill] = gw.now()
        else:
            # Only the Maelstrom of an ice imp does that here
            self.was_interrupted = gw.now()

    def become_unstoppable(self):
        is_due = self.since(I_AM_UNSTOPPABLE) >= UNSTOPPABLE_LASTS and is_ready(I_AM_UNSTOPPABLE)
        if is_due and gw.agents.foes_in_range(LONGBOW) > 0:
            gw.skills.use_skill(I_AM_UNSTOPPABLE)
            self.used[I_AM_UNSTOPPABLE] = gw.now()

    def renew_mantra(self):
        """Only against interrupts, as each one costs energy then."""
        if not self.expects_interrupts or self.since(MANTRA_OF_RESOLVE) < MANTRA_LASTS:
            return
        was_interrupted = gw.now() - self.was_interrupted <= INTERRUPT_MEMORY
        if not was_interrupted and all(foe.model != ICE_IMP for foe in gw.agents.foes(LONGBOW)):
            return
        if is_ready(MANTRA_OF_RESOLVE) and energy() >= 5:
            gw.skills.use_skill(MANTRA_OF_RESOLVE)
            self.used[MANTRA_OF_RESOLVE] = gw.now()

    def begin_fight(self):
        self.fights = True
        self.used.pop(SHIELD_OF_JUDGMENT, None)
        self.become_unstoppable()
        self.spike()

    def spike(self):
        if gw.agents.player().is_casting:
            return
        echo = gw.skills.skillbar()[ARCANE_ECHO - 1]
        if echo.skill == SHIELD_OF_JUDGMENT_ID:
            if self.since(SHIELD_OF_JUDGMENT) >= ECHO_DELAY and echo.is_recharged and energy() >= 10:
                self.judge(ARCANE_ECHO)
            return
        if not echo.is_recharged or not is_ready(SHIELD_OF_JUDGMENT) or not gw.agents.foes(SPELLCAST):
            return
        # The protection comes first
        if is_ready(SHIELD_OF_ABSORPTION) or self.since(PROTECTIVE_SPIRIT) > 8 or energy() < 40:
            return
        gw.skills.use_skill(ARCANE_ECHO)
        if energy() >= 10:
            self.judge(SHIELD_OF_JUDGMENT)

    def judge(self, slot):
        foes = gw.agents.foes(SPELLCAST)
        if foes:
            self.begin(slot, foes[0])
            # Also if it failed, as in the original
            self.used[SHIELD_OF_JUDGMENT] = gw.now()

    def fight(self):
        count = gw.agents.foes_in_range(FIGHT_RANGE)
        if not self.fights:
            if count == 0:
                raise gw.Error("there are no siege golems")
            self.begin_fight()
        until = gw.now() + FIGHT_LIMIT
        while count > 0:
            if gw.now() > until:
                gw.warn(f"{count} golems still live, but the time is over")
                break
            self.keep_up()
            self.approach_foe()
            gw.sleep(0.25)
            gw.agents.check_alive()
            count = gw.agents.foes_in_range(FIGHT_RANGE)

    def approach_foe(self):
        me = gw.agents.player()
        foes = gw.agents.foes(FIGHT_RANGE)
        if foes and not me.is_casting and me.distance_to(foes[0]) > SPELLCAST:
            gw.move.start(foes[0])

    def pick_up_loot(self):
        self.expects_interrupts = False
        gw.sleep_about(1.5)
        self.is_looting = True
        gw.items.pick_up_items(while_walking=self.stay_alive)
        gw.agents.check_alive()

    def pick_up_on_the_way(self):
        """Then nobody has to come back for it."""
        self.looked_for_loot = gw.now()
        until = gw.now() + LOOT_LIMIT

        def go_on():
            if gw.now() > until:
                raise Enough
            self.stay_alive()

        self.is_looting = True
        try:
            gw.items.pick_up_items(SPIRIT, go_on)
        except Enough:
            pass
        self.is_looting = False

    def stay_alive(self):
        self.keep_up()
        # Until the spell is done, as a step would break it off
        until = gw.now() + 3
        while gw.agents.player().is_casting and gw.now() < until:
            gw.sleep(0.06)
