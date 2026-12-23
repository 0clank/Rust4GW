"""Kills the spirit slaves of The Shattered Ravines with the scythe of an assassin, in the same rounds as Spirit Slaves.

Ported from src/farms/SpiritSlavesSin.au3 of BotsHub, Copyright 2025 caustic-kronos, Apache License 2.0. Changed: written in
Python for Rust4GW.
"""

import gw
from gw import ADJACENT, AREA, EARSHOT, NEARBY, SPELLCAST
from shattered_ravines import ROUNDS, Ravines, is_crippled

# The skills of the build in the JSON file
YOU_ARE_ALL_WEAKLINGS = 1
CRIPPLING_VICTORY = 2
REAP_IMPURITIES = 3
VOW_OF_STRENGTH = 4
GRENTHS_AURA = 5
SHROUD_OF_DISTRESS = 6
I_AM_UNSTOPPABLE = 7
CRITICAL_AGILITY = 8

WEAPON_SET = 4
# As in the original. It means strikes, but the game counts 25 points for each, so one strike is enough for it
CRIPPLING_VICTORY_ADRENALINE = 6
REAP_IMPURITIES_ADRENALINE = 5

FIGHT_RANGE = SPELLCAST + 200
FIGHT_LIMIT = 10 * 60
# How long a turn of the fight takes in the original, by its comments. It only waits 10 ms itself
TURN = 0.2
# Turns in which the player tries to get to another place
MOVE_TURNS = 6
# Turns until it tries that again
MOVE_PAUSE = 20
STUCK_TURNS = 100


def run(gw):
    gw.step(1, ROUNDS + 1, "Running to The Shattered Ravines")
    ravines = Ravines(kill_group, kill_at_once)
    ravines.run_there()
    ravines.play_rounds()


def kill_group(target):
    gw.move.approach(target)
    prepare()
    gw.move.start(target)
    gw.sleep_about(1)
    kill()


def kill_at_once():
    """For foes that have noticed the player too early."""
    gw.move.run_to((-7475, -8040))
    prepare()
    kill()


def prepare():
    for _ in range(15):
        if energy() >= 25:
            break
        gw.sleep(1)
        gw.agents.check_alive()
    for skill, least in [(SHROUD_OF_DISTRESS, 10), (VOW_OF_STRENGTH, 5), (CRITICAL_AGILITY, 5)]:
        if gw.skills.is_recharged(skill) and energy() >= least:
            gw.skills.use_skill(skill)
            gw.sleep_about(0.08)


def kill():
    Fight().kill()
    gw.agents.check_alive()
    if is_crippled():
        # As in the original. "I Am Unstoppable!", which would help, is another one
        gw.skills.use_skill(CRITICAL_AGILITY)
    gw.items.pick_up_items()


def energy():
    return gw.agents.player().energy


def foes_near(distance):
    return gw.agents.foes_in_range(distance)


def stay_alive(renew_shroud=False):
    if renew_shroud or shroud_time_left() <= 5:
        gw.skills.use_skill(SHROUD_OF_DISTRESS)
    if foes_near(NEARBY) == 0:
        return
    if gw.skills.is_recharged(VOW_OF_STRENGTH) and energy() >= 5:
        gw.skills.use_skill(VOW_OF_STRENGTH)
    foes = gw.agents.foes()
    if foes:
        gw.skills.use_skill(YOU_ARE_ALL_WEAKLINGS, foes[0])
    gw.skills.use_skill(I_AM_UNSTOPPABLE)
    if gw.agents.player().health < 0.9:
        gw.skills.use_skill(GRENTHS_AURA)
    if energy() > 12 and gw.skills.effect_time_left("CRITICAL_AGILITY") <= 0.5:
        gw.skills.use_skill(CRITICAL_AGILITY)


def shroud_time_left():
    return max(map(gw.skills.effect_time_left, ("SHROUD_OF_DISTRESS", "SHROUD_OF_DISTRESS_PVP")))


def densest_place():
    """The foe with the most others around it, of these the one furthest away. None without foes."""
    me = gw.agents.player()
    foes = gw.agents.foes(EARSHOT)

    def worth(foe):
        return sum(foe.distance_to(other) <= AREA for other in foes), me.distance_to(foe)

    return max(foes, key=worth, default=None)


class Fight:
    def __init__(self):
        # Where the player goes without attacking: a foe as it was then
        self.goal = None
        self.turns = 0
        # The goal is the foe furthest away, as the first one was not reached
        self.is_second_try = False
        self.pause = 0
        # Crippling Victory was used, so Reap Impurities comes next
        self.has_crippled = False
        self.stuck_turns = 0

    def kill(self):
        stay_alive(renew_shroud=True)
        gw.party.change_weapon_set(WEAPON_SET)
        if gw.skills.use_skill(CRITICAL_AGILITY):
            gw.sleep_about(0.12)
        stay_alive()
        until = gw.now() + FIGHT_LIMIT
        while foes_near(FIGHT_RANGE) > 0 or self.goal is not None:
            gw.agents.check_alive()
            if gw.now() > until:
                gw.warn("The fight took too long")
                break
            if self.goal is not None:
                self.go_on()
            else:
                self.strike()
            gw.sleep(TURN)
        gw.sleep_about(0.5)
        gw.party.change_weapon_set(WEAPON_SET)

    def go_on(self):
        me = gw.agents.player()
        if me.distance_to(self.goal) <= ADJACENT:
            self.set_goal(None)
            self.is_second_try = False
            return
        self.turns += 1
        stay_alive()
        if self.turns > MOVE_TURNS:
            self.try_another()
        elif self.turns in (2, 4):
            # To one side, and then to the other
            side = -1 if self.turns == 2 else 1
            x, y = me.position
            to_x, to_y = self.goal.position
            gw.move.start((x - (to_y - y) * 0.7 * side, y + (to_x - x) * 0.7 * side))
        else:
            gw.move.start(self.goal)

    def try_another(self):
        foes = gw.agents.foes(FIGHT_RANGE)
        if foes and not self.is_second_try:
            self.set_goal(foes[-1])
            self.is_second_try = True
            return
        # Then it fights where it is
        self.set_goal(None)
        self.is_second_try = False
        self.pause = MOVE_PAUSE

    def set_goal(self, goal):
        self.goal = goal
        self.turns = 0

    def strike(self):
        foes = gw.agents.foes()
        if not foes:
            return
        target = foes[0]
        gw.agents.change_target(target)
        if gw.agents.player().distance_to(target) > ADJACENT:
            gw.move.start(target)
            return
        gw.agents.attack(target)
        self.use_attack_skill(target)
        stay_alive()
        self.stuck_turns += 1
        if self.stuck_turns > STUCK_TURNS:
            self.stuck_turns = 0
            gw.move.unstick()
        if self.pause > 0:
            self.pause -= 1
        elif foes_near(ADJACENT) <= 2:
            place = densest_place()
            if place is not None and gw.agents.player().distance_to(place) > ADJACENT:
                self.set_goal(place)

    def use_attack_skill(self, target):
        """Reap Impurities takes a condition away. After Crippling Victory that is not the weakness, which protects the player."""
        skill, least = CRIPPLING_VICTORY, CRIPPLING_VICTORY_ADRENALINE
        if self.has_crippled:
            skill, least = REAP_IMPURITIES, REAP_IMPURITIES_ADRENALINE
        slot = gw.skills.skillbar()[skill - 1]
        if slot.is_recharged and slot.adrenaline >= least:
            gw.skills.start_skill(skill, target)
            self.has_crippled = not self.has_crippled
