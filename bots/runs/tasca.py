"""Runs through Tasca's Demise, past all foes, and opens the chests on the way.

Ported from src/runs/Tasca.au3 of BotsHub, by caustic-kronos, with Gahais, Copyright 2025 caustic-kronos, Apache License
2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import SPELLCAST, SPIRIT
from pongmei import somebody_behind
from support import ChestWalk, Support

WAY_OUT = [(-10000, 18875), (-9250, 19850)]
WAY_BACK = [(-9250, 19850), (-10000, 18875)]

# The skills of the builds in the JSON file
DEADLY_PARADOX = 1
SHADOW_FORM = 2
SHROUD_OF_DISTRESS = 3
DWARVEN_STABILITY = 4
I_AM_UNSTOPPABLE = 5
DARK_ESCAPE = 6
DEATHS_CHARGE = 7
HEART_OF_SHADOW = 8

# Places in the list of heroes: Melonni, Kahmu, MOX and Tahlkora, then General Morgahn, Master of Whispers and Olias
HEALERS = [2, 1, 3, 4]
CURERS = [5, 6, 7]
HEROES_AT = (-11300, 21389)

NEAR = 1.5 * SPELLCAST
FAR = SPIRIT + 500

# The points, and how far it looks for chests there
WAY = [
    ((-2000, 17500), None),
    ((1000, 16500), NEAR),
    ((3000, 15000), None),
    ((5900, 14500), None),
    ((6750, 14500), NEAR),
    ((8000, 15000), None),
    ((9500, 16000), None),
    ((10500, 18000), NEAR),
    ((11500, 19500), NEAR),
    # The chests are very far away here
    ((12500, 21000), SPIRIT),
    ((13000, 23500), NEAR),
    ((12000, 25000), NEAR),
    ((11500, 26000), NEAR),
    ((9750, 26750), NEAR),
    ((7750, 26125), NEAR),
    ((6500, 27500), NEAR),
    # One can be at the northern end of the map, and one at the western end
    ((5000, 28000), FAR),
    ((4000, 27000), FAR),
    ((4000, 26000), SPIRIT),
    ((5000, 25000), None),
    ((6000, 22000), NEAR),
    ((4500, 21500), None),
    ((3000, 21500), SPIRIT),
]

# A chest that is not on the way. It can be seen from two points
BONUS = (5500, 18000)
BONUS_RANGE = 2000
BONUS_SEEN_FROM = [(5900, 14500), (4500, 21500)]
BONUS_WAY = [(6000, 21500), (7000, 20500)]

# How often the player stands still before it gets free, and before the point is left out. Lying on the ground takes 2 seconds
BLOCKED = 10
BLOCKED_END = 20
# The original has no limits for these
POINT_LIMIT = 120
ENERGY_LIMIT = 30
SHADOW_FORM_LIMIT = 60


def run(gw):
    # The original only looks once it is outside
    if gw.items.count_carried("LOCKPICK") == 0:
        raise gw.Refused("there are no lockpicks to open chests")
    gw.travel.leave_outpost(WAY_OUT, "TASCAS_DEMISE", WAY_BACK)
    Runner().run()


class Runner:
    def __init__(self):
        self.support = Support(HEALERS, CURERS)
        # When these were used last
        self.shadow_form = None
        self.dwarven_stability = None
        self.shroud_of_distress = None
        self.opened = 0

    def run(self):
        eat_cupcake()
        self.support.stay_here()
        self.support.cast()
        gw.party.flag_party(HEROES_AT)
        self.survive()
        gw.move.start((-4000, 19000))
        gw.sleep(10)

        has_bonus = False
        for number, (point, chest_range) in enumerate(WAY, start=1):
            gw.step(number, len(WAY), f"Point {number}")
            self.run_to(point)
            if point in BONUS_SEEN_FROM and not has_bonus:
                has_bonus = bonus_chest() is not None
                gw.info(f"Bonus chest: {'yes' if has_bonus else 'no'}")
            if chest_range is not None:
                self.open_chests(chest_range)
        if has_bonus:
            self.open_bonus_chest()
        gw.info(f"Opened {self.opened} chests")

    def open_bonus_chest(self):
        for point in BONUS_WAY:
            self.run_to(point)
        chest = bonus_chest()
        if chest is not None:
            foe = foe_nearest_to(chest)
            if foe is not None:
                gw.skills.use_skill(DEATHS_CHARGE, foe)
        self.open_chests(NEAR)
        gw.sleep_about(1)

    def open_chests(self, distance):
        self.opened += gw.items.open_chests(distance, ChestWalk(self.survive, get_free))
        gw.agents.check_alive()

    def run_to(self, point):
        """Goes on without having arrived if something is in the way, as the original."""
        gw.agents.check_alive()
        until = gw.now() + POINT_LIMIT
        blocked = 0
        gw.move.start(point)
        while gw.agents.player().distance_to(point) > 150 and blocked < BLOCKED_END and gw.now() < until:
            self.support.cast()
            if not gw.agents.player().is_moving:
                blocked += 1
                gw.move.start(point)
            self.survive(point)
            if blocked > BLOCKED and gw.agents.player().energy >= 10:
                foe = foe_nearest_to(point)
                if foe is not None and gw.skills.is_recharged(DEATHS_CHARGE):
                    gw.skills.use_skill(DEATHS_CHARGE, foe)
                    blocked = 0
                elif gw.skills.is_recharged(HEART_OF_SHADOW):
                    gw.skills.use_skill(HEART_OF_SHADOW, somebody_behind(point))
                    blocked = 0
            gw.sleep_about(0.25)
            gw.agents.check_alive()

    def survive(self, point=None):
        if is_over(self.shadow_form, 19.5):
            is_near = are_foes_near()
            if is_near or point is not None and are_foes_ahead(point):
                if is_near:
                    gw.skills.use_skill(I_AM_UNSTOPPABLE)
                    wait_for_energy(20)
                self.use_shadow_form()
        if is_over(self.shroud_of_distress, 62) and has_energy(10):
            gw.skills.use_skill(SHROUD_OF_DISTRESS)
            self.shroud_of_distress = gw.now()

    def use_shadow_form(self):
        until = gw.now() + SHADOW_FORM_LIMIT
        while gw.skills.is_recharged(SHADOW_FORM) and gw.now() < until:
            gw.agents.check_alive()
            # Late in the casting, so that it still works when Shadow Form begins to recharge
            gw.skills.use_skill_with(SHADOW_FORM, DEADLY_PARADOX, 0.75)
            gw.sleep(0.05)
        self.shadow_form = gw.now()
        gw.sleep(0.05)
        if is_over(self.dwarven_stability, 34) and has_energy(5):
            gw.skills.use_skill(DWARVEN_STABILITY)
            self.dwarven_stability = gw.now()
            gw.sleep(0.05)
        if has_energy(5):
            gw.skills.use_skill(DARK_ESCAPE)


def eat_cupcake():
    """In each run, whatever the user's settings say about consumables, as the original."""
    try:
        if not gw.items.use_item("BIRTHDAY_CUPCAKE"):
            gw.warn("There is no Birthday Cupcake")
    except gw.CommandLost as error:
        gw.warn(f"Going on without a Birthday Cupcake: {error}")


def is_over(used_at, seconds):
    return used_at is None or gw.now() - used_at > seconds


def has_energy(energy):
    return gw.agents.player().energy >= energy


def wait_for_energy(energy):
    until = gw.now() + ENERGY_LIMIT
    while not has_energy(energy) and are_foes_near() and gw.now() < until:
        gw.agents.check_alive()
        gw.sleep(0.25)


def are_foes_near():
    return gw.agents.foes_in_range(SPELLCAST) > 0


def are_foes_ahead(point):
    far = gw.agents.player().distance_to(point)
    return any(foe.distance_to(point) < far for foe in gw.agents.foes(SPELLCAST + 350))


def foe_nearest_to(point):
    """Only those that Death's Charge can reach."""
    return min(gw.agents.foes(SPELLCAST), key=lambda foe: foe.distance_to(point), default=None)


def bonus_chest():
    return next(iter(gw.items.chests(BONUS_RANGE, BONUS)), None)


def get_free():
    """On the way to a chest."""
    foes = gw.agents.foes()
    if gw.skills.is_recharged(HEART_OF_SHADOW):
        gw.skills.use_skill(HEART_OF_SHADOW, next(iter(foes), None))
    elif gw.skills.is_recharged(DEATHS_CHARGE):
        in_reach = gw.agents.foes(SPELLCAST)
        if in_reach:
            gw.skills.use_skill(DEATHS_CHARGE, in_reach[-1])
