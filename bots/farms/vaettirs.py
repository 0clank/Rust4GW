"""Gathers the vaettirs of Jaga Moraine in two groups, kills them, and leaves the area and comes back for the next ones.

Ported from src/farms/Vaettirs.au3 of BotsHub, by gigi, changed by Pink Musen, Deroni93, Dragonel, Night and Gahais,
Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import ADJACENT, AREA, NEARBY, SPELLCAST

# The way there takes about 3 minutes, and a round 4, so one run has several. The original goes on without end
ROUNDS = 10
FREE_SLOTS = 5
# Without this much time left, no new round begins. A guess: time for fights where the player gets stuck
LONGEST_ROUND = 12 * 60

# The skills of the builds in the JSON file. The assassin and the mesmer have the same ones
DEADLY_PARADOX = 1
SHADOW_FORM = 2
SHROUD_OF_DISTRESS = 3
HEART_OF_SHADOW = 4
WAY_OF_PERFECTION = 5
CHANNELING = 6
ARCANE_ECHO = 7
WASTRELS_DEMISE = 8

MONK_PROTECTIVE_SPIRIT = 3
MONK_BALTHAZARS_AURA = 5
MONK_KIRINS_WRATH = 6
MONK_SYMBOL_OF_WRATH = 7
MONK_BALTHAZARS_SPIRIT = 8

ELEMENTALIST_GLYPH_OF_SWIFTNESS = 1
ELEMENTALIST_OBSIDIAN_FLESH = 2
ELEMENTALIST_STONEFLESH_AURA = 3
ELEMENTALIST_ELEMENTAL_LORD = 4
ELEMENTALIST_MANTRA_OF_EARTH = 5

# ID_WASTRELS_DEMISE in GWA2_ID_Skills.au3
WASTRELS_DEMISE_ID = 1335
MAP_PIECES = ["MAP_PIECE_TL", "MAP_PIECE_TR", "MAP_PIECE_BL", "MAP_PIECE_BR"]

THROUGH_BJORA_MARCHES = [
    (15003, -16598),
    (15003, -16598),
    (12699, -14589),
    (11628, -13867),
    (10891, -12989),
    (10517, -11229),
    (10209, -9973),
    (9296, -8811),
    (7815, -7967),
    (6266, -6328),
    (4940, -4655),
    (3867, -2397),
    (2279, -1331),
    (7, -1072),
    (7, -1072),
    (-1752, -1209),
    (-3596, -1671),
    (-5386, -1526),
    (-6904, -283),
    (-7711, 364),
    (-9537, 1265),
    (-11141, 857),
    (-12730, 371),
    (-13379, 40),
    (-14925, 1099),
    (-16183, 2753),
    (-17803, 4439),
    (-18852, 5290),
    (-19250, 5431),
    (-19968, 5564),
]
LEFT_GROUP = [
    (12496, -22600),
    (11375, -22761),
    (10925, -23466),
    (10917, -24311),
    (9910, -24599),
    (8995, -23177),
    (8307, -23187),
    (8213, -22829),
    (8307, -23187),
    (8213, -22829),
    (8740, -22475),
    (8880, -21384),
    (8684, -20833),
    (8982, -20576),
]
RIGHT_GROUP = [
    (10196, -20124),
    (9976, -18338),
    (11316, -18056),
    (10392, -17512),
    (10114, -16948),
    (10729, -16273),
    (10810, -15058),
    (11120, -15105),
    (11670, -15457),
    (12604, -15320),
    (12476, -16157),
]
TO_THE_SPOT = [
    (12920, -17032),
    (12847, -17136),
    (12720, -17222),
    (12617, -17273),
    (12518, -17305),
]
# Exactly here, with a wall to the right, no vaettir loses the player
SPOT = (12480, -17336)

# The original has no limit for these
POINT_LIMIT = 120
RENEWAL_LIMIT = 60


def run(gw):
    farmer = Farmer()
    if farmer.is_monk:
        # The health that this title gives does not fit a build with 55 health
        gw.party.show_title(None)
    gw.step(1, ROUNDS + 1, "Running to Jaga Moraine")
    run_to_jaga_moraine(farmer)
    for number in range(1, ROUNDS + 1):
        gw.step(number + 1, ROUNDS + 1, f"Round {number}")
        farm(farmer)
        if number == ROUNDS:
            break
        if gw.items.free_slots() < FREE_SLOTS:
            gw.info("The bags are nearly full")
            break
        if gw.time_left() < LONGEST_ROUND:
            gw.info("There is no time for another round")
            break
        come_back(farmer)


def run_to_jaga_moraine(farmer):
    gw.move.move_to((-26000, 16000))
    gw.travel.exit_to((-26472, 16217), "BJORA_MARCHES")
    gw.sleep_about(0.5)
    # Goes nowhere, but uses the cupcake if the user permits it
    gw.move.move_to(gw.agents.player())
    gw.sleep_about(0.5)
    for point in THROUGH_BJORA_MARCHES:
        run_past_foes(farmer, point)
    gw.travel.exit_to((-20076, 5580), "JAGA_MORAINE")
    gw.sleep_about(1)


def run_past_foes(farmer, point):
    use_weapons()
    until = gw.now() + POINT_LIMIT
    gw.move.start(point)
    while gw.agents.player().distance_to(point) > NEARBY:
        gw.agents.check_alive()
        if gw.now() > until:
            raise gw.Error(f"did not get to {point} in Bjora Marches")
        me = gw.agents.player()
        foe = nearest_foe()
        far = me.distance_to(foe) if foe is not None else float("inf")
        if far < 1300 and me.energy > 20:
            farmer.renew()
        if not farmer.is_elementalist:
            me = gw.agents.player()
            if me.health < 0.9 and me.energy > 10:
                farmer.renew_shroud()
            if me.health < 0.5 and far < 500 and gw.agents.player().energy > 5:
                gw.skills.use_skill(HEART_OF_SHADOW, foe)
        if not gw.agents.player().is_moving:
            gw.move.start(point)
        gw.sleep_about(0.5)


def farm(farmer):
    use_weapons()
    if farmer.is_monk:
        gw.skills.use_skill(MONK_BALTHAZARS_SPIRIT)
    if farmer.is_elementalist:
        gw.skills.use_skill(ELEMENTALIST_ELEMENTAL_LORD)
    gw.sleep_about(0.5)
    take_blessing()
    gather(farmer)
    farmer.kill()
    gw.agents.check_alive()
    gw.sleep(1)
    pick_up_loot(farmer)
    gw.agents.check_alive()


def take_blessing():
    # The original leaves it out once the title is complete, but scripts cannot read the points
    try:
        gw.npc.talk((13400, -20800), dialogs=[0x84])
    except gw.Error as error:
        gw.agents.check_alive()
        gw.warn(f"No blessing of the Norn: {error}")
    gw.sleep_about(0.35)


def gather(farmer):
    gw.move.run_to((13172, -22137))
    for point in LEFT_GROUP:
        go_on_to(farmer, point)
    wait_for_group(farmer, 12, 6)
    for point in RIGHT_GROUP:
        go_on_to(farmer, point)
    wait_for_group(farmer, 15, 5)
    for point in TO_THE_SPOT:
        go_on_to(farmer, point)
    gw.move.run_to(SPOT, 0)
    gw.agents.check_alive()


def wait_for_group(farmer, before, after):
    farmer.stay_alive_for(before)
    if not farmer.is_elementalist:
        foe = nearest_foe()
        is_near = foe is not None and foe.distance_to(gw.agents.player()) < SPELLCAST
        gw.skills.use_skill(HEART_OF_SHADOW, foe if is_near else None)
    farmer.stay_alive_for(after)


def go_on_to(farmer, point):
    if farmer.is_elementalist:
        arrived = gw.move.run_through(point, farmer.stay_alive, timeout=15)
    else:
        arrived = gw.move.run_through(point, farmer.stay_alive, HEART_OF_SHADOW, 100)
    if not arrived:
        gw.info("The vaettirs are all around, so they are fought here")
        farmer.kill()
        # Items fall a moment later. The original only waits for them after the last fight of a round
        farmer.stay_alive_for(1)
        pick_up_loot(farmer)


def pick_up_loot(farmer):
    gw.items.pick_up_items(while_walking=farmer.stay_alive, also=MAP_PIECES)


def come_back(farmer):
    """Leaves the area and enters it again, for new vaettirs."""
    go_on_to(farmer, (12289, -17700))
    go_on_to(farmer, (15318, -20351))
    gw.move.run_to((15600, -20500))
    gw.travel.exit_to((16250, -20531), "BJORA_MARCHES")
    gw.move.run_to((-19968, 5564))
    gw.travel.exit_to((-20500, 5600), "JAGA_MORAINE")
    gw.sleep_about(1)


def nearest_foe():
    return next(iter(gw.agents.foes()), None)


def use_weapons():
    # Again and again, as the game does not tell whether it has changed them
    gw.party.change_weapon_set(3)
    gw.sleep_about(0.1)


def energy():
    return gw.agents.player().energy


class Farmer:
    """Keeps the enchantments of the player up, and kills. Somebody has to call `stay_alive` all the time."""

    def __init__(self):
        profession = gw.agents.player().profession
        self.is_monk = profession == "monk"
        self.is_elementalist = profession == "elementalist"
        # When a skill was used last
        self.used = {}

    def since(self, skill):
        return gw.now() - self.used.get(skill, float("-inf"))

    def use_now(self, skill):
        gw.skills.use_skill(skill)
        # Also if it failed, as in the original
        self.used[skill] = gw.now()

    def since_main(self):
        """Time since the enchantment that keeps the player alive."""
        return self.since(ELEMENTALIST_OBSIDIAN_FLESH if self.is_elementalist else SHADOW_FORM)

    def stay_alive_for(self, seconds):
        until = gw.now() + seconds
        while gw.now() < until:
            gw.agents.check_alive()
            gw.sleep_about(0.1)
            self.stay_alive()

    def stay_alive(self):
        me = gw.agents.player()
        foes = [me.distance_to(foe) for foe in gw.agents.foes(1400)]
        if not foes:
            if me.health < 0.6 and not self.is_monk and not self.is_elementalist:
                self.renew_shroud()
            return
        in_area = sum(far < AREA for far in foes)
        adjacent = sum(far < ADJACENT for far in foes)
        self.renew()
        if (
            not self.is_monk
            and not self.is_elementalist
            and (
                adjacent > 20
                or gw.agents.player().health < 0.6
                or foes[0] < SPELLCAST
                and not gw.skills.has_effect("SHROUD_OF_DISTRESS")
            )
        ):
            self.renew_shroud()
        self.renew()
        if in_area > 5 and not self.is_monk:
            self.renew_channeling()
        self.renew()

    def renew(self):
        if self.is_elementalist:
            self.renew_obsidian_flesh()
        else:
            self.renew_shadow_form()

    def renew_shadow_form(self):
        age, least = (19.5, 30) if self.is_monk else (19, 20)
        if self.since(SHADOW_FORM) <= age or energy() <= least:
            return
        if self.is_monk:
            # Only once and right before Shadow Form, or it does not reduce the damage
            gw.skills.use_skill(MONK_PROTECTIVE_SPIRIT)
        gw.skills.use_skill(DEADLY_PARADOX)
        gw.skills.use_when_recharged(SHADOW_FORM)
        if not self.is_monk:
            gw.skills.use_when_recharged(WAY_OF_PERFECTION)
        # Also if one of them failed, as in the original
        self.used[SHADOW_FORM] = gw.now()

    def renew_obsidian_flesh(self):
        ready = gw.skills.is_recharged
        if (
            ready(ELEMENTALIST_ELEMENTAL_LORD)
            and not ready(ELEMENTALIST_OBSIDIAN_FLESH)
            and not ready(ELEMENTALIST_STONEFLESH_AURA)
        ):
            gw.skills.use_skill(ELEMENTALIST_ELEMENTAL_LORD)
        if self.since(ELEMENTALIST_OBSIDIAN_FLESH) > 21 and energy() > 30:
            gw.skills.use_skill(ELEMENTALIST_GLYPH_OF_SWIFTNESS)
            gw.skills.use_when_recharged(ELEMENTALIST_OBSIDIAN_FLESH)
            self.used[ELEMENTALIST_OBSIDIAN_FLESH] = gw.now()
        if ready(ELEMENTALIST_STONEFLESH_AURA) and energy() > 15:
            gw.skills.use_skill(ELEMENTALIST_STONEFLESH_AURA)
        # Those that bring energy are not needed on the way there
        if not gw.map.is_on("JAGA_MORAINE"):
            return
        if (
            self.since(CHANNELING) > 20
            and self.since(ELEMENTALIST_OBSIDIAN_FLESH) < 19
            and not ready(ELEMENTALIST_STONEFLESH_AURA)
            and energy() > 5
        ):
            self.use_now(CHANNELING)
        if (
            self.since(ELEMENTALIST_MANTRA_OF_EARTH) > 40
            and self.since(ELEMENTALIST_OBSIDIAN_FLESH) < 19
            and energy() > 10
        ):
            self.use_now(ELEMENTALIST_MANTRA_OF_EARTH)

    def renew_shroud(self):
        if self.since(SHROUD_OF_DISTRESS) > 50 and self.since(SHADOW_FORM) < 18 and energy() > 10:
            self.use_now(SHROUD_OF_DISTRESS)

    def renew_channeling(self):
        if self.since(CHANNELING) > 22 and self.since_main() < 19:
            self.use_now(CHANNELING)

    def kill(self):
        use_weapons()
        # Right after the enchantments were renewed, so that there is time to kill
        until = gw.now() + RENEWAL_LIMIT
        while self.since_main() > 5 and gw.agents.foes_in_range(AREA) > 0:
            if gw.now() > until:
                gw.warn("The enchantments were not renewed in time, so the fight begins without")
                break
            gw.sleep(0.1)
            self.stay_alive()
            gw.agents.check_alive()
        if self.is_monk:
            self.kill_with_smiting()
        else:
            self.kill_with_wastrels()

    def kill_with_wastrels(self):
        if gw.agents.foes_in_range(AREA) == 0:
            return
        until = gw.now() + 100
        # The echo becomes a second Wastrel's Demise
        gw.skills.use_skill(ARCANE_ECHO)
        self.demise(WASTRELS_DEMISE)
        while gw.agents.foes_in_range(AREA) > 0 and gw.now() < until:
            gw.agents.check_alive()
            self.stay_alive()
            if gw.skills.skillbar()[ARCANE_ECHO - 1].skill == WASTRELS_DEMISE_ID:
                self.demise(ARCANE_ECHO)
            self.demise(WASTRELS_DEMISE)
            gw.sleep_about(0.1)

    def demise(self, slot):
        if not gw.skills.is_recharged(slot):
            return
        for foe in gw.agents.foes(NEARBY):
            if foe.is_enchanted and not foe.is_hexed:
                gw.skills.use_skill(slot, foe)
                return

    def kill_with_smiting(self):
        until = gw.now() + 120
        while gw.agents.foes_in_range(AREA) > 0 and gw.now() < until:
            gw.agents.check_alive()
            self.stay_alive()
            for skill, least in [(MONK_BALTHAZARS_AURA, 25), (MONK_KIRINS_WRATH, 5), (MONK_SYMBOL_OF_WRATH, 5)]:
                if self.since(SHADOW_FORM) < 16 and energy() > least:
                    gw.skills.use_skill(skill)
            gw.sleep_about(0.1)
