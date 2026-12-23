"""Runs through Jaya Bluffs as a dervish, and kills the groups of sensali on the way.

Ported from src/farms/Feathers.au3 of BotsHub, by caustic-kronos, with Gahais, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import ADJACENT, AREA, EARSHOT

# Those that are behind the player are left out: from how far from the exit each one is on the way
IN_THE_HARBOR = [(5000, (17000, 12400)), (4400, (19000, 13450)), (1800, (18750, 16000))]
BEFORE_THE_EXIT = (17300, 17300)
EXIT = (16800, 17550)
WAY_BACK = [(10500, -13100), (10970, -13360)]

# The skills of the build in the JSON file
DWARVEN_STABILITY = 1
ZEALOUS_RENEWAL = 2
PIOUS_HASTE = 3
INTIMIDATING_AURA = 4
SAND_SHARDS = 5
MYSTIC_REGENERATION = 6
VOW_OF_STRENGTH = 7
EREMITES_ATTACK = 8

# Claw, Darkfeather and Cutter
SENSALI = (3995, 3997, 3999)
# MOB_AGGRO_RANGE in Utils.au3
AGGRO = EARSHOT + 10

TO_THE_SENSALI = [(9000, -12400), (7950, -10800), (3300, -8950), (1550, -6650)]
PLACES = [
    (0, -5000, "Sensali group 1"),
    (-1000, -3500, "Spot 1 - Plain"),
    (-1000, -2500, "Sensali group 2"),
    (1000, -500, "Sensali group 3"),
    (-500, 1500, "Spot 2 - Shrine"),
    (-1000, 2500, "Sensali group 4"),
    (-2400, -1000, "Sensali group 2 bis"),
    (-3000, -3000, "Spot 3 - Promontory"),
    (-4500, -3000, "Sensali group 5"),
    (-6000, -3500, "Spot 4 - Downhill"),
    (-7000, -2500, "Sensali group 6"),
    (-5000, -3500, "Spot 5 - Bridge"),
    (-5000, -7000, "Sensali group 7"),
    (-8500, -8500, "Sensali group 8"),
    (-10000, -9000, "Sensali group 9"),
    (-8500, -6500, "Spot 3 - Over the lake"),
    (-9750, -5000, "Spot 4 - Slightly further"),
    (-10500, -3000, "Sensali group 10"),
    (-10000, -500, "Spot 5 - Under mountain"),
    (-9500, 2500, "Sensali group 11"),
    (-10000, 4000, "Spot 6 - The Island"),
    (-10500, 5500, "Sensali group 12"),
    (-11000, 2500, "Spot 7 - On the ledge"),
    (-12500, 5000, "Sensali group 13"),
    (-12500, 500, "Yeti warrior boss"),
    (-14500, -2500, "Sensali group 14"),
]

# The original has no limit for these three
POINT_LIMIT = 120
RECHARGE_LIMIT = 60
FIGHT_LIMIT = 120


def run(gw):
    leave_harbor()
    farmer = Farmer()
    gw.step(1, len(PLACES) + 1, "Running to the sensali")
    for point in TO_THE_SENSALI:
        gw.move.run_to(point, 0, farmer.speed_up)
    for number, (x, y, name) in enumerate(PLACES, start=2):
        gw.step(number, len(PLACES) + 1, name)
        if farmer.look_for_sensali((x, y)):
            farmer.fight()


def leave_harbor():
    far = gw.agents.player().distance_to(BEFORE_THE_EXIT)
    way = [point for least, point in IN_THE_HARBOR if far > least]
    gw.travel.leave_outpost([*way, BEFORE_THE_EXIT, EXIT], "JAYA_BLUFFS", WAY_BACK)


def sensali(distance):
    """Those this close to the player, the nearest first."""
    return [foe for foe in gw.agents.foes(distance) if foe.model in SENSALI]


def furthest_sensali():
    return next(reversed(sensali(EARSHOT)), None)


def is_near(agent):
    return gw.agents.player().distance_to(agent) < AREA


def use_if_ready(skill):
    if gw.skills.is_recharged(skill):
        gw.skills.use_skill(skill)


class Farmer:
    def __init__(self):
        self.regenerated_at = float("-inf")

    def regenerate(self):
        if gw.now() - self.regenerated_at > 24 and gw.skills.is_recharged(MYSTIC_REGENERATION):
            gw.skills.use_skill(MYSTIC_REGENERATION)
            self.regenerated_at = gw.now()

    def speed_up(self):
        if gw.skills.is_recharged(PIOUS_HASTE):
            use_if_ready(DWARVEN_STABILITY)
            gw.skills.use_skill(ZEALOUS_RENEWAL)
            gw.sleep_about(0.25)
            gw.skills.use_skill(PIOUS_HASTE)
        if gw.agents.player().health < 0.7:
            self.regenerate()

    def look_for_sensali(self, place):
        """Goes to a place until sensali are near. False if it gets there without."""
        until = gw.now() + POINT_LIMIT
        while not sensali(AGGRO):
            if gw.agents.player().distance_to(place) <= AREA:
                return False
            if gw.now() > until:
                raise gw.Error(f"did not get to {place}")
            self.speed_up()
            gw.move.start(place)
            gw.sleep_about(1)
            gw.agents.check_alive()
        return True

    def fight(self):
        # These last long
        use_if_ready(INTIMIDATING_AURA)
        use_if_ready(SAND_SHARDS)
        self.regenerate()
        self.go_among_them()
        self.wait_for_them()
        # These do not
        gw.skills.use_skill(VOW_OF_STRENGTH)
        gw.sleep_about(0.25)
        gw.skills.use_skill(ZEALOUS_RENEWAL)
        gw.sleep_about(0.25)
        if not self.strike():
            # As in the original, which does not look for loot then
            return
        self.kill_the_rest()
        gw.sleep_about(0.25)
        gw.items.pick_up_items()
        gw.items.open_chests()

    def go_among_them(self):
        """To the furthest: either it stays away to cast, or they are fighting a yeti."""
        target = furthest_sensali()
        for tries in range(10):
            if target is None:
                # The original walks to the point 0, 0 then
                return
            self.regenerate()
            if tries > 6:
                gw.move.unstick()
            gw.move.start(target)
            gw.sleep_about(1)
            gw.agents.check_alive()
            target = gw.agents.agent(target)
            if target is None or is_near(target):
                target = furthest_sensali()
            if target is not None and is_near(target):
                return

    def wait_for_them(self):
        until = gw.now() + RECHARGE_LIMIT
        tries = 0
        while gw.now() < until:
            target = furthest_sensali()
            is_far = target is not None and gw.agents.player().distance_to(target) > AREA
            if gw.skills.is_recharged(ZEALOUS_RENEWAL) and not (is_far and tries < 10):
                return
            self.regenerate()
            gw.sleep_about(1)
            tries += 1
            if tries > 5:
                gw.move.unstick()
            gw.agents.check_alive()

    def strike(self):
        """Uses Eremite's Attack until it worked. False after 8 tries."""
        for _ in range(8):
            if not gw.skills.is_recharged(EREMITES_ATTACK):
                return True
            foe = next(iter(gw.agents.foes(ADJACENT)), None)
            if foe is None:
                gw.move.unstick()
            # Without a foe this only takes time, in which one may come
            gw.skills.use_skill(EREMITES_ATTACK, foe)
            gw.sleep_about(0.25)
            gw.agents.check_alive()
        return False

    def kill_the_rest(self):
        until = gw.now() + FIGHT_LIMIT
        while foes := gw.agents.foes(AREA):
            if foes[0].model not in SENSALI:
                return
            if gw.now() > until:
                gw.warn("Some sensali still live, but the time is over")
                return
            self.regenerate()
            use_if_ready(VOW_OF_STRENGTH)
            gw.agents.attack(foes[0])
            gw.sleep_about(0.75)
            gw.agents.check_alive()
