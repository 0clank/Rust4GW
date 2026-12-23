"""Fights the Am Fah of Wajjun Bazaar in three places, as a monk who lives by Protective Spirit and Spirit Bond while
"Vengeful Was Khanhei" and Retribution kill those who hit.

Ported from src/runs/AmFah600SpiritBond.au3 of BotsHub, Copyright 2025 caustic-kronos, Apache License 2.0. Changed: written in
Python for Rust4GW, without the log for finding mistakes.
"""

import math

import gw
from gw import AREA, EARSHOT, LONGBOW

# One round takes about 8 minutes. The original goes on until the player has died twice
ROUNDS = 4
FREE_SLOTS = 5
# Without this much time left, no new round begins
LONGEST_ROUND = 15 * 60
DEATHS = 2

QUEST = "REFUSE_TO_DRINK"
ACCEPT = 0x814F01
PROGRESS = 0x814F05

WAY_OUT = [(-22000, 12500), (-21750, 14500)]
WAY_BACK = [(9100, -19600), (9100, -20500)]
TOSAI = (15790, -14951)
FROM_NAHPUI = [
    (9032, -19395),
    (7606, -18046),
    (5777, -17714),
    (4299, -17071),
    (2942, -16271),
    (2673, -15746),
    (2818, -14502),
    (4041, -14150),
    (6489, -14511),
    (8938, -14764),
    (10087, -12923),
    (11230, -12575),
    (12378, -11805),
    (14019, -11786),
    (14966, -12071),
    (15388, -13325),
    TOSAI,
]
UNDERCITY_SIDE = (16510, -9978)
FROM_UNDERCITY = [
    UNDERCITY_SIDE,
    (16045, -10158),
    (15955, -10434),
    (15862, -10711),
    (15774, -10987),
    (15693, -11267),
    (15612, -11547),
    (15532, -11827),
    (15461, -12169),
    (15446, -12402),
    (15449, -12634),
    (15455, -12868),
    (15463, -13101),
    (15473, -13334),
    (15484, -13563),
    (15497, -13799),
    (15500, -13856),
    (15552, -14022),
    (15607, -14188),
    (15662, -14354),
    (15716, -14518),
    (15771, -14686),
    (15825, -14851),
    TOSAI,
]
TO_PLACE_2 = [
    (15356, -13349),
    (15254, -12895),
    (15140, -12565),
    (15030, -12293),
    (14941, -12080),
    (14849, -11864),
    (14763, -11650),
    (14681, -11431),
    (14611, -11212),
    (14590, -10979),
    (14575, -10398),
    (14557, -10051),
    (14540, -9818),
    (14518, -9587),
    (14496, -9358),
    (14469, -9068),
    (14441, -8777),
    (14415, -8488),
    (14400, -8373),
    (14383, -8257),
    (14377, -8086),
    (14393, -7975),
    (14374, -7858),
    (14369, -7828),
    (14337, -7157),
]
# The marksmen of place 2 may stand further north
SEARCH = [
    (14328, -6947),
    (14246, -6871),
    (14166, -6790),
    (14096, -6696),
    (14017, -6613),
    (13948, -6519),
    (13880, -6424),
    (13812, -6331),
    (13738, -6230),
]
TO_PLACE_3 = [
    (14368, -7122),
    (14469, -8312),
    (14465, -9187),
    (14476, -9653),
    (14501, -10320),
    (14447, -10779),
    (14328, -11047),
    (14239, -11198),
    (14052, -11490),
    (13978, -11580),
    (13794, -11718),
    (13449, -11753),
    (13098, -11767),
    (12633, -11793),
    (12166, -11817),
    (11701, -11844),
    (11236, -11878),
    (11194, -11881),
]
INTO_AGGRO = [(10940, -11899), (10872, -11902), (10640, -11918)]
# The two last points of the original are so close to the exit that the map may change on the way there
FROM_PLACE_3_TO_UNDERCITY = [
    (11214, -11907),
    (12375, -11825),
    (13421, -11771),
    (14476, -11754),
    (14701, -11804),
    (14958, -12027),
    (15218, -11906),
    (15560, -11366),
    (15878, -10673),
    (16228, -10209),
    (16603, -10067),
]
FROM_SHRINE_TO_UNDERCITY = [
    (15644, -9505),
    (15546, -9810),
    (15598, -9976),
    (15685, -10010),
    (15975, -9989),
    (16267, -9972),
    (16500, -9958),
    (16730, -9945),
]
TO_UNDERCITY = (17133, -9929)
OUT_OF_UNDERCITY = [(-16309, -6894), (-16580, -6900)]

# The skills of the builds in the JSON file
PROTECTIVE_SPIRIT = 1
SPIRIT_BOND = 2
SNOW_STORM = 3
VENGEFUL_WAS_KHANHEI = 4
VANGUARD_ASSASSIN = 5
RETRIBUTION = 6
ESSENCE_BOND = 7
BALTHAZARS_SPIRIT = 8
COSTS = {
    PROTECTIVE_SPIRIT: 10,
    SPIRIT_BOND: 10,
    SNOW_STORM: 10,
    VENGEFUL_WAS_KHANHEI: 5,
    VANGUARD_ASSASSIN: 15,
    RETRIBUTION: 1,
    ESSENCE_BOND: 1,
    BALTHAZARS_SPIRIT: 1,
}
EFFECTS = {
    PROTECTIVE_SPIRIT: "PROTECTIVE_SPIRIT",
    SPIRIT_BOND: "SPIRIT_BOND",
    VENGEFUL_WAS_KHANHEI: "VENGEFUL_WAS_KHANHEI",
    RETRIBUTION: "RETRIBUTION",
    ESSENCE_BOND: "ESSENCE_BOND",
    BALTHAZARS_SPIRIT: "BALTHAZARS_SPIRIT",
}
LASTING = (RETRIBUTION, ESSENCE_BOND, BALTHAZARS_SPIRIT)

HERO = 1
INCOMING = 1
FALL_BACK = 2
HERO_AT = (13879, -6658)
SPEED_EVERY = 10

# In the original: AMFAH600_MARKSMAN_MODEL_ID, AMFAH600_NECROMANCER_MODEL_ID, AMFAH600_HEALER_MODEL_ID
MARKSMAN = 4256
NECROMANCER = 4257
HEALER = 4258

# They are used again this long after the last time, while there is enough energy, so that one failure does not matter
AGAIN_AFTER = {PROTECTIVE_SPIRIT: 10, SPIRIT_BOND: 4}
ENERGY_FOR_AGAIN = 20
ENERGY_FOR_KILLING = 20
KILLING_RANGE = 1200
# Marksmen on higher ground shoot further than their bows
THREAT = LONGBOW + 200
FEW = 4
VERY_FEW = 3
# With very few foes and no damage for this long, one stands where it cannot hit
STALEMATE = 12

APPROACH_LIMIT = 90
ENERGY_LIMIT = 90
QUEST_LIMIT = 30
PULL_LIMIT = 60
REVIVE_LIMIT = 60
# Traps of dead assassins are gone after this long
TRAPS_LAST = 90

GROUP_2 = (15410, -13349)


def run(gw):
    gw.travel.leave_outpost(WAY_OUT, "WAJJUN_BAZAAR", WAY_BACK)
    deaths = 0
    for number in range(1, ROUNDS + 1):
        gw.step(number, ROUNDS, f"Round {number}")
        monk = Monk()
        go_to_tosai(monk)
        take_quest(monk)
        is_last = number == ROUNDS
        try:
            fight_everywhere(monk)
            if gw.items.free_slots() < FREE_SLOTS:
                gw.info("The bags are nearly full")
                return
            if is_last or not has_time():
                return
            follow(FROM_PLACE_3_TO_UNDERCITY)
        except gw.Error as error:
            if isinstance(error, gw.Interrupted) or not is_dead():
                raise
            deaths += 1
            if deaths >= DEATHS or is_last or not has_time():
                raise
            wait_for_revival()
            follow(FROM_SHRINE_TO_UNDERCITY)
        come_back()


def has_time():
    if gw.time_left() >= LONGEST_ROUND:
        return True
    gw.info("There is no time for another round")
    return False


def wait_for_revival():
    gw.info("The player died. Beginning again through The Undercity, once in a run")
    try:
        gw.wait_until("the revival", REVIVE_LIMIT, lambda: not is_dead(), 1)
    except gw.Timeout:
        raise gw.Error("the player died and was not revived") from None


def come_back():
    """Through The Undercity, for new foes and without the quest being fought for."""
    gw.travel.exit_to(TO_UNDERCITY, "THE_UNDERCITY")
    gw.move.run_to(OUT_OF_UNDERCITY[0])
    gw.travel.exit_to(OUT_OF_UNDERCITY[1], "WAJJUN_BAZAAR")


def follow(points):
    for point in points:
        gw.move.run_to(point)
        gw.sleep_about(0.12)


# Before the fight


def go_to_tosai(monk):
    monk.cast_in_time(RETRIBUTION, unless_active=True)
    hero = Hero()
    way = FROM_NAHPUI
    if gw.agents.player().distance_to(UNDERCITY_SIDE) < 2200:
        way = FROM_UNDERCITY
        hero.send_away(5)
    start = gw.now()
    for place, point in enumerate(way):
        if gw.now() - start > APPROACH_LIMIT:
            raise gw.Error("the way to Brother Tosai took too long")
        hero.speed_up()
        if place == len(way) - 5:
            # In time, so that the foes do not see him
            hero.flag()
        monk.prepare()
        gw.move.run_to(point)
        monk.prepare()
        gw.sleep_about(0.12)

    until = gw.now() + ENERGY_LIMIT
    while not all(has(skill) for skill in LASTING):
        gw.agents.check_alive()
        if gw.now() > until:
            raise gw.Error("Retribution, Essence Bond and Balthazar's Spirit are not all active")
        monk.prepare()
        gw.sleep_about(0.12)
    if not hero.is_away() and not hero.send_away(9):
        gw.warn("The hero did not get to his place in time")


def take_quest(monk):
    monk.cast_in_time(PROTECTIVE_SPIRIT)
    if gw.quests.is_in_log(QUEST):
        if monk.awake(EARSHOT):
            return
        gw.info("The quest is in the log already. Taking it anew")
        gw.quests.abandon(QUEST)
        gw.sleep(0.5)

    until = gw.now() + 5
    while not has(PROTECTIVE_SPIRIT) and gw.now() < until:
        monk.keep_up()
        gw.sleep_about(0.08)

    # The foes may be hostile although the quest is not in the log
    until = gw.now() + QUEST_LIMIT
    while not gw.quests.is_in_log(QUEST):
        gw.agents.check_alive()
        if gw.now() > until:
            gw.quests.abandon(QUEST)
            raise gw.Error("Brother Tosai did not give the quest Refuse to Drink")
        gw.npc.talk(TOSAI)
        if gw.quests.is_in_log(QUEST):
            break
        gw.npc.answer([0x84, ACCEPT])
        for _ in range(10):
            monk.keep_up()
            gw.sleep_about(0.025)
        gw.npc.answer([PROGRESS])
        soon = gw.now() + 2.5
        while not monk.awake(EARSHOT) and gw.now() < soon:
            monk.keep_up()
            gw.sleep_about(0.05)
        if monk.awake(EARSHOT):
            break
    # Nothing but staying alive at first
    monk.keep_up_for(5, 0.05)


class Hero:
    """He makes the player faster on the way, and then stands far away from the foes."""

    def __init__(self):
        self.last = None
        self.used_at = -math.inf

    def speed_up(self):
        if gw.now() - self.used_at < SPEED_EVERY:
            return
        skill = FALL_BACK if self.last == INCOMING else INCOMING
        if gw.skills.is_recharged(skill, HERO):
            gw.skills.start_hero_skill(HERO, skill)
            self.last = skill
            self.used_at = gw.now()

    def flag(self):
        gw.party.flag_hero(HERO, HERO_AT)

    def is_away(self):
        for hero in gw.party.heroes():
            agent = gw.agents.agent(hero.agent) if hero.number == HERO and hero.agent is not None else None
            if agent is not None:
                return agent.distance_to(HERO_AT) < 260
        return False

    def send_away(self, limit):
        until = gw.now() + limit
        while gw.now() < until:
            gw.agents.check_alive()
            self.flag()
            gw.sleep_about(0.22)
            if self.is_away():
                return True
        return False


# The fights


def fight_everywhere(monk):
    gw.info("Place 1: drawing the second group to Brother Tosai")
    pull_second_group(monk)
    if not monk.fight(120, 140, EARSHOT):
        raise gw.Error("no Am Fah came to Brother Tosai")
    monk.wait_and_loot()

    gw.info("Place 2: the marksmen in the north")
    follow(TO_PLACE_2)
    look_for_marksmen(monk)
    if not monk.fight(90, 250, LONGBOW):
        gw.warn("There was nobody in the second place")
    monk.wait_and_loot()

    gw.info("Place 3: the last group")
    go_to_place_3(monk)
    if not monk.fight(180, 250, LONGBOW, kills_after=10):
        gw.warn("There was nobody in the third place")
    monk.wait_and_loot()


def pull_second_group(monk):
    """Goes towards them until they follow, but not among them."""
    until = gw.now() + PULL_LIMIT
    began = gw.agents.player().distance_to(GROUP_2)
    blocked = 0
    while gw.now() < until:
        gw.agents.check_alive()
        monk.keep_up()
        if is_close_to_group_2(began):
            break
        gw.move.start(GROUP_2)
        gw.sleep_about(0.1)
        if not gw.agents.player().is_moving:
            blocked += 1
            if blocked > 3:
                gw.move.start(gw.Position(*GROUP_2).towards(blocked * math.pi / 4, AREA * 1.5))
                gw.sleep(1)
    monk.keep_up()
    gw.agents.check_alive()


def is_close_to_group_2(began):
    me = gw.agents.player().position
    left = me.distance_to(GROUP_2)
    if left <= 700:
        return True
    # Before that, those of the first group stand ahead too
    if began - left < 500:
        return False
    ahead_x, ahead_y = (GROUP_2[0] - me.x) / left, (GROUP_2[1] - me.y) / left
    for foe in gw.agents.foes(850):
        far = foe.distance_to(me)
        if far < 500:
            continue
        x, y = foe.position
        if ((x - me.x) * ahead_x + (y - me.y) * ahead_y) / far >= 0.5:
            return True
    return False


def look_for_marksmen(monk):
    if monk.awake(EARSHOT):
        return
    for point in SEARCH:
        monk.keep_up()
        gw.move.run_to(point)
        monk.keep_up()
        if monk.awake(EARSHOT):
            return
        gw.sleep_about(0.12)


def go_to_place_3(monk):
    follow(TO_PLACE_3)
    gw.wait_until("the energy", ENERGY_LIMIT, is_full_of_energy, 0.12, alive=True)
    for skill in (PROTECTIVE_SPIRIT, SPIRIT_BOND, VENGEFUL_WAS_KHANHEI):
        monk.cast_in_time(skill)
    # Only just into the aggro: further on there are traps
    for point in INTO_AGGRO:
        until = gw.now() + 25
        while gw.agents.player().distance_to(point) >= 220 and gw.now() < until:
            gw.agents.check_alive()
            monk.keep_up_moving()
            gw.move.start(point)
            gw.sleep_about(0.1)
        if monk.awake(LONGBOW):
            break
        gw.sleep_about(0.12)
    gw.agents.check_alive()


def has(skill):
    return gw.skills.has_effect(EFFECTS[skill])


def energy():
    return gw.agents.player().energy


def is_full_of_energy():
    me = gw.agents.player()
    return me.energy >= me.max_energy - 0.2


def is_dead():
    me = gw.agents.player()
    return me.is_dead or me.health <= 0


class Monk:
    def __init__(self):
        self.cast_at = {}
        self.health = None
        self.hurt_at = gw.now()
        # The necromancer that the last assassin was sent to
        self.assassin_on = None
        self.has_let_go = False

    def cast(self, skill, target=None, least=0):
        """Whether it was told to. `least` is the energy to have, if that is more than the skill costs."""
        if not gw.skills.is_recharged(skill) or energy() < max(COSTS[skill], least):
            return False
        gw.skills.use_skill(skill, target)
        self.cast_at[skill] = gw.now()
        gw.sleep_about(0.025)
        return True

    def cast_in_time(self, skill, unless_active=False):
        if unless_active and has(skill):
            return
        until = gw.now() + ENERGY_LIMIT
        while not self.cast(skill):
            gw.agents.check_alive()
            if gw.now() > until:
                raise gw.Error(f"there was not enough energy for skill {skill}")
            gw.sleep_about(0.08)

    def prepare(self):
        """One of the lasting enchantments, whenever the energy is full."""
        if is_full_of_energy():
            missing = next((skill for skill in LASTING if not has(skill)), None)
            if missing is not None:
                self.cast(missing)

    # Foes. Those that stand there and have noticed nobody do not count, as in the original

    def awake(self, distance):
        foes = gw.agents.foes(distance)
        return [foe for foe in foes if foe.is_fighting or foe.is_moving or foe.is_casting]

    def is_low_on_income(self):
        """With few foes, or only those left who hardly hit, Essence Bond brings little energy."""
        if 0 < len(self.awake(THREAT)) <= FEW:
            return True
        models = {foe.model for foe in self.awake(EARSHOT)}
        return HEALER in models and models <= {HEALER, MARKSMAN}

    def has_only_healers(self):
        return {foe.model for foe in self.awake(THREAT)} == {HEALER}

    def is_stalemate(self):
        return 1 <= len(self.awake(THREAT)) <= VERY_FEW and gw.now() - self.hurt_at > STALEMATE

    # Staying alive

    def keep_up_for(self, seconds, pause):
        until = gw.now() + seconds
        while gw.now() < until:
            gw.agents.check_alive()
            self.keep_up()
            gw.sleep_about(pause)

    def keep_up(self):
        me = gw.agents.player()
        if me.is_dead:
            return
        if self.health is None or me.health < self.health:
            self.hurt_at = gw.now()
        self.health = me.health

        is_near = bool(self.awake(EARSHOT))
        if self.is_low_on_income():
            # A healer alone does no harm, so all energy is for killing him
            if self.has_only_healers():
                self.let_go()
                return
            for skill in (SPIRIT_BOND, VENGEFUL_WAS_KHANHEI):
                if not has(skill) and self.cast(skill):
                    return
            if not has(PROTECTIVE_SPIRIT) and (is_near or energy() > 25):
                self.cast(PROTECTIVE_SPIRIT)
            return
        self.renew(PROTECTIVE_SPIRIT)
        if is_near and self.renew(SPIRIT_BOND) and not has(VENGEFUL_WAS_KHANHEI):
            # Only right after Spirit Bond, so that it never comes too late
            self.cast(VENGEFUL_WAS_KHANHEI)

    def let_go(self):
        """Ends the three lasting enchantments, once in a round, as each of them holds back energy."""
        if self.has_let_go:
            return
        self.has_let_go = True
        gw.info("Only healers are left. Ending the lasting enchantments for more energy")
        for skill in LASTING:
            try:
                gw.skills.drop_enchantment(EFFECTS[skill])
            except gw.CommandLost as error:
                # It only takes longer with it
                gw.warn(f"{error}. Going on")

    def renew(self, skill, least=ENERGY_FOR_AGAIN):
        if not has(skill):
            return self.cast(skill)
        is_old = gw.now() - self.cast_at.get(skill, -math.inf) > AGAIN_AFTER[skill]
        return is_old and self.cast(skill, least=least)

    def keep_up_moving(self):
        """Only what is needed, as each skill stops the player."""
        if not self.renew(PROTECTIVE_SPIRIT, least=0) and not has(SPIRIT_BOND):
            self.cast(SPIRIT_BOND)

    def keep_up_waiting(self):
        if self.awake(LONGBOW + 400):
            for skill in (PROTECTIVE_SPIRIT, SPIRIT_BOND, VENGEFUL_WAS_KHANHEI):
                if not has(skill) and self.cast(skill):
                    return

    def wait_and_loot(self):
        gw.info("Waiting until the traps are gone")
        until = gw.now() + TRAPS_LAST
        while gw.now() < until:
            gw.agents.check_alive()
            self.keep_up_waiting()
            gw.sleep_about(0.25)
        gw.items.pick_up_items()
        gw.agents.check_alive()

    # Killing

    def fight(self, limit, drift, target_range, kills_after=0):
        """Holds the place where the player stands. Whether there was anybody."""
        start = gw.now()
        anchor = gw.agents.player().position
        was_anybody = False
        while gw.now() - start < limit:
            gw.agents.check_alive()
            self.keep_up()
            if gw.now() - start >= kills_after and (self.send_assassin() or self.use_snow_storm()):
                # The game may have walked towards the target
                gw.move.start(anchor)
                gw.sleep_about(0.06)
                continue
            foes = self.awake(THREAT)
            was_anybody = was_anybody or bool(foes)
            if not foes and gw.now() - start > 8:
                return was_anybody
            if gw.agents.player().distance_to(anchor) > drift:
                gw.move.start(anchor)
                gw.sleep_about(0.03)
            target = self.nearest(HEALER, target_range) or self.nearest(NECROMANCER, target_range)
            target = target or next(iter(self.awake(EARSHOT)), None)
            if target is not None:
                gw.agents.change_target(target)
            gw.sleep_about(0.025)
        gw.agents.check_alive()
        raise gw.Error("some Am Fah still live, but the time is over")

    def nearest(self, model, distance, but=None):
        foes = self.awake(distance)
        return next((foe for foe in foes if foe.model == model and foe.id != but), None)

    def weakest_healer(self):
        healers = [foe for foe in self.awake(KILLING_RANGE) if foe.model == HEALER]
        return min(healers, key=lambda foe: foe.health, default=None)

    def can_kill(self, skill, needs_protection):
        if not gw.skills.is_recharged(skill) or energy() < ENERGY_FOR_KILLING:
            return False
        if needs_protection:
            if not has(SPIRIT_BOND) or not has(PROTECTIVE_SPIRIT) and not self.is_low_on_income():
                return False
        return gw.agents.player().health >= 0.5 or len(self.awake(EARSHOT)) <= 3

    def pick_target(self):
        """First a necromancer without an assassin, as they outlive everything else, and then the weakest healer."""
        return (
            self.nearest(NECROMANCER, KILLING_RANGE, but=self.assassin_on)
            or self.nearest(NECROMANCER, KILLING_RANGE)
            or self.weakest_healer()
        )

    def send_assassin(self):
        if not self.can_kill(VANGUARD_ASSASSIN, needs_protection=not self.has_only_healers()):
            return False
        target = self.pick_target()
        if target is None and len(self.awake(THREAT)) <= VERY_FEW:
            target = self.nearest(MARKSMAN, KILLING_RANGE)
        if target is None and self.is_stalemate():
            target = self.nearest(MARKSMAN, LONGBOW)
        if target is None:
            return False
        self.assassin_on = target.id
        return self.cast(VANGUARD_ASSASSIN, target)

    def use_snow_storm(self):
        if not self.can_kill(SNOW_STORM, needs_protection=True):
            return False
        target = self.pick_target()
        if target is None and self.is_stalemate():
            target = self.nearest(MARKSMAN, LONGBOW)
        return target is not None and self.cast(SNOW_STORM, target)
