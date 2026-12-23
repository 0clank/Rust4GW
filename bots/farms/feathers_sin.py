"""Runs through Jaya Bluffs as an assassin with a scythe, and kills the groups of sensali on the way.

Ported from src/farms/FeathersSin.au3 of BotsHub, by GitHub Copilot, after Feathers.au3 by caustic-kronos, Copyright 2026,
Apache License 2.0. Changed: written in Python for Rust4GW. It fails if it meets no sensali, and stops resting when some come.
"""

import math

import gw
from feathers import leave_harbor, sensali

# The skills of the build in the JSON file
CHILLING_VICTORY = 1
GRENTHS_FINGERS = 2
EREMITES_ATTACK = 3
ONSLAUGHT = 4
GRENTHS_AURA = 5
SHROUD_OF_DISTRESS = 6
WAY_OF_PERFECTION = 7
CRITICAL_AGILITY = 8

SCYTHE = 4

TO_THE_SENSALI = [(9000, -12680), (7588, -10609), (2900, -9700), (1540, -6995)]
PLACES = [
    (-472, -4342),
    (-1536, -1686),
    (586, -76),
    (-1556, 2786),
    (-2229, -815),
    (-5247, -3290),
    (-6994, -2273),
    (-5042, -6638),
    (-11040, -8577),
    (-10860, -2840),
    (-14900, -3000),
    (-12200, 150),
    (-12500, 4000),
    (-12111, 1690),
    (-10303, 4110),
    (-10500, 5500),
    (-9700, 2400),
]
CLOSE_ENOUGH = 250
# For one place with its fights
PLACE_LIMIT = 5 * 60
OTHER_LIMITS = {(-2229, -815): 2 * 60}

# It gets ready when sensali are this close, and fights while they are closer
SEEN = 1200
FIGHT_RANGE = 900
FIGHT_LIMIT = 2 * 60

# How much earlier a skill is used again than it ends
ONSLAUGHT_EARLIER = 1.2
DEFENSE_EARLIER = 5
ONSLAUGHT_LASTS = 11

# Between two places
RESTED_ENERGY = 37
RESTED_HEALTH = 455
REST_LIMIT = 30


def run(gw):
    leave_harbor()
    farmer = Farmer()
    gw.step(1, len(PLACES) + 1, "Running to the sensali")
    farmer.run_there()
    for number, place in enumerate(PLACES, start=2):
        gw.step(number, len(PLACES) + 1, f"Sensali group {number - 1}")
        farmer.clear(place)
        # Not after the first one, as in the original
        if number > 2:
            farmer.rest()
    farmer.check_result()


def use_if_ready(skill):
    if gw.skills.is_recharged(skill):
        gw.skills.use_skill(skill)


class Farmer:
    def __init__(self):
        # Onslaught is only for running until the first fight
        self.has_fought = False
        self.onslaught_at = -math.inf

    def run_there(self):
        for point in TO_THE_SENSALI:
            if not gw.move.run_to(point, CLOSE_ENOUGH, self.sprint):
                raise gw.Error(f"did not get to {point}")

    def check_result(self):
        gw.agents.check_alive()
        if not self.has_fought:
            raise gw.Error("there are no sensali")

    def sprint(self):
        if self.has_fought:
            return
        is_old = gw.now() - self.onslaught_at >= ONSLAUGHT_LASTS
        if is_old or gw.skills.effect_time_left("ONSLAUGHT") <= ONSLAUGHT_EARLIER:
            if gw.skills.is_recharged(ONSLAUGHT):
                gw.skills.use_skill(ONSLAUGHT)
                self.onslaught_at = gw.now()

    def defend(self, is_urgent=False):
        """Nothing before the first fight."""
        if not self.has_fought:
            return
        if is_urgent or gw.skills.effect_time_left("SHROUD_OF_DISTRESS") <= DEFENSE_EARLIER:
            use_if_ready(SHROUD_OF_DISTRESS)
        if gw.skills.effect_time_left("WAY_OF_PERFECTION") <= DEFENSE_EARLIER:
            use_if_ready(WAY_OF_PERFECTION)

    def rest(self):
        """Without renewing the enchantments, which take energy. The original goes on resting when sensali come."""
        until = gw.now() + REST_LIMIT
        while gw.now() < until and not sensali(SEEN):
            gw.agents.check_alive()
            if is_rested(gw.agents.player()):
                return
            gw.sleep(0.25)

    def clear(self, place):
        """Goes to a place and kills the sensali that it meets on the way."""
        gw.items.use_consumables()
        until = gw.now() + OTHER_LIMITS.get(place, PLACE_LIMIT)
        blocked = steps = angle = 0
        gw.move.start(place)
        while gw.agents.player().distance_to(place) > CLOSE_ENOUGH:
            if gw.now() > until:
                raise gw.Error(f"did not get to {place}")
            gw.agents.check_alive()
            self.sprint()
            self.defend(gw.agents.player().health < 0.9)
            if sensali(SEEN):
                self.fight()
            if not gw.agents.player().is_moving:
                blocked += 1
                if blocked > 5:
                    # In another direction each time
                    angle += 40
                    x, y = gw.agents.player().position
                    gw.move.start((x + 300 * math.sin(angle), y + 300 * math.cos(angle)))
                    gw.sleep(2)
                gw.move.start(place)
            steps += 1
            if steps % 26 == 0:
                gw.move.unstick()
            gw.sleep_about(0.25)
        gw.agents.check_alive()

    def fight(self):
        gw.move.unstick()
        self.has_fought = True
        self.defend(is_urgent=True)
        target = next(iter(gw.agents.foes()), None)
        gw.party.change_weapon_set(SCYTHE)
        if gw.skills.is_recharged(CRITICAL_AGILITY):
            gw.skills.use_skill(CRITICAL_AGILITY)
            gw.sleep_about(0.12)
        use_if_ready(ONSLAUGHT)
        self.defend()
        if target is not None and gw.agents.player().energy >= 5:
            gw.skills.use_skill(EREMITES_ATTACK, target)

        until = gw.now() + FIGHT_LIMIT
        rounds = 0
        while sensali(FIGHT_RANGE):
            if gw.now() > until:
                raise gw.Error("some sensali still live, but the time is over")
            gw.agents.check_alive()
            self.strike()
            rounds += 1
            if rounds % 101 == 0:
                gw.move.unstick()
            gw.sleep(0.25)
        gw.agents.check_alive()

        gw.sleep_about(0.5)
        gw.items.pick_up_items()
        gw.items.open_chests()
        gw.party.change_weapon_set(SCYTHE)

    def strike(self):
        # Whoever stands closest, also if it is no sensali
        target = next(iter(gw.agents.foes()), None)
        if target is None:
            return
        gw.agents.attack(target)
        self.defend()
        use_if_ready(GRENTHS_AURA)
        if len(sensali(300)) > 1:
            use_if_ready(GRENTHS_FINGERS)
        use_if_ready(ONSLAUGHT)
        if gw.agents.player().energy >= 5:
            gw.skills.use_skill(CHILLING_VICTORY, target)
            gw.skills.use_skill(EREMITES_ATTACK, target)


def is_rested(me):
    """Someone who cannot have that much is rested with all of it."""
    has_energy = me.energy >= min(RESTED_ENERGY, me.max_energy)
    # The points are not known before the first wound
    return has_energy and (me.health >= 0.99 or (me.health_points or 0) >= RESTED_HEALTH)
