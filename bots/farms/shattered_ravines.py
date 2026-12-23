"""The way to The Shattered Ravines and the waves of spirit slaves there, for the bots that kill them.

Ported from src/farms/SpiritSlaves.au3 of BotsHub, by caustic-kronos, with Gahais, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import AREA, EARSHOT, NEARBY

OUTPOST = "BONE_PALACE"
DOMAIN = "JOKOS_DOMAIN"
RAVINES = "THE_SHATTERED_RAVINES"

# The way there is long, so one run has several rounds. The original goes on without end
ROUNDS = 4
FREE_SLOTS = 5
# Without this much time left, no new round begins. A round takes about 10 minutes
LONGEST_ROUND = 20 * 60
# How often it runs to the ravines before it gives up. The original does not
WAY_TRIES = 3

# On the wurm the skills are others. This one makes it faster
WURM_FASTER = 5

WURM = (-10950, 4250)
# Where the foes come together
BOTTOM = (-8500, -6400)
TOP = (-8900, -4600)
# Close enough that foes notice the player. Utils.au3: MOB_AGGRO_RANGE
AGGRO = 1010
BALL = 8
BALL_LIMIT = 120
REVIVE_LIMIT = 60


class Ravines:
    """`kill_group(target)` is for slaves that stand together, `kill_at_once()` for those that have noticed the player too early.
    `hurry()` makes the player faster, if the build can."""

    def __init__(self, kill_group, kill_at_once, hurry=lambda: None):
        self.kill_group = kill_group
        self.kill_at_once = kill_at_once
        self.hurry = hurry

    def run_there(self):
        for number in range(1, WAY_TRIES + 1):
            try:
                self.run_through_domain()
                return
            except gw.Error:
                if number == WAY_TRIES or not gw.agents.player().is_dead:
                    raise
                gw.info("The player died on the way, trying again")
                gw.travel.travel_to(OUTPOST)

    def play_rounds(self):
        won = 0
        for number in range(1, ROUNDS + 1):
            gw.step(number + 1, ROUNDS + 1, f"Round {number}")
            try:
                if number > 1:
                    self.come_back()
                self.go_to_the_slaves()
                self.play_round()
                won += 1
            except gw.Error:
                if not gw.agents.player().is_dead:
                    raise
                wait_for_revival()
            if gw.items.free_slots() < FREE_SLOTS:
                gw.info("The bags are nearly full")
                break
            if number < ROUNDS and gw.time_left() < LONGEST_ROUND:
                gw.info("There is no time for another round")
                break
        gw.info(f"Won {won} rounds")
        if won == 0:
            raise gw.Error("the player died in every round")

    def run_through_domain(self):
        gw.travel.leave_outpost([(-14500, 6000), (-14800, 3400)], DOMAIN, resign=False)
        gw.sleep_about(0.5)
        self.hurry()
        gw.move.run_to((-12650, 2600))
        gw.move.run_to(WURM)
        gw.sleep_about(0.5)
        gw.info("Taking the wurm")
        gw.items.use_object(WURM)
        gw.sleep_about(1.5)
        gw.skills.use_skill(WURM_FASTER)
        gw.move.run_to((-8255, 5320))
        # From here on there can be foes on the way
        for point in [(-8600, 10600), (-8250, 12800)]:
            if gw.agents.foes(EARSHOT):
                gw.skills.use_skill(WURM_FASTER)
            gw.move.run_to(point)
        gw.move.run_to((-3850, 19200), while_running=get_away)
        gw.move.run_to((-4500, 19700))
        gw.sleep_about(3)
        gw.move.run_to((-4500, 19700))
        gw.agents.check_alive()
        enter_ravines()

    def go_to_the_slaves(self):
        # Fast, as foes are close to the entrance
        gw.move.run_to((-9700, -10750))
        self.hurry()
        gw.move.run_to((-7900, -10550))

    def come_back(self):
        """Leaves the ravines and enters them again, for new slaves."""
        if gw.map.is_on(RAVINES):
            for point in [(-7800, -10250), (-9000, -10900), (-10500, -11000)]:
                self.hurry()
                gw.move.run_to(point)
            gw.travel.exit_to((-10650, -11300), DOMAIN)
            gw.sleep_about(0.5)
        enter_ravines()

    def play_round(self):
        for group in range(1, 6):
            if group != 4:
                gw.move.run_to((-7465, -7900), 0)
            if group == 1:
                wait_for_allies_to_die()
            is_together = True
            # The first three groups come from the bottom, the second and the last one from the top too
            if group <= 3:
                is_together = wait_for_ball(BOTTOM)
            if group in (2, 5):
                is_together = wait_for_ball(TOP)
            gw.agents.check_alive()
            gw.info(f"Killing group {group}")
            if not is_together:
                self.kill_at_once()
            elif not self.find_and_kill() and group == 1:
                raise gw.Error("no slaves came. Is the quest Destroy the Ungrateful Slaves completed? It must not be")
            gw.agents.check_alive()

    def find_and_kill(self):
        """False if nobody is there."""
        foes = gw.agents.foes(2 * EARSHOT, around=(-8850, -5500))
        if not foes:
            # Something may still lie there from the group before
            gw.items.pick_up_items()
            return False
        self.kill_group(min(foes, key=gw.agents.player().distance_to))
        return True


def get_away():
    if gw.agents.foes(NEARBY) and gw.skills.is_recharged(WURM_FASTER):
        gw.skills.use_skill(WURM_FASTER)


def enter_ravines():
    gw.move.run_to((-4500, 20150))
    gw.travel.exit_to((-4500, 21000), RAVINES)


def wait_for_revival():
    gw.info("The player died, waiting for the resurrection shrine")
    until = gw.now() + REVIVE_LIMIT
    while gw.agents.player().is_dead:
        if gw.now() > until:
            raise gw.Error("the player died and was not revived")
        gw.sleep_about(1)


def wait_for_allies_to_die():
    """They are killed first, by the slaves."""
    until = gw.now() + BALL_LIMIT
    while any(is_ally(agent) and agent.distance_to((-8600, -5810)) < EARSHOT for agent in gw.agents.all()):
        if gw.now() > until:
            gw.warn("Waited too long for the opponents of the slaves to die")
            return
        gw.sleep_about(2)
        gw.agents.check_alive()


def is_ally(agent):
    return agent.kind == "living" and agent.allegiance == "npc" and not agent.is_dead and agent.health > 0


def wait_for_ball(place):
    """Waits until the foes stand close together. False if one has come close enough to the player to notice it."""
    until = gw.now() + BALL_LIMIT
    while gw.now() < until:
        gw.sleep_about(1)
        gw.agents.check_alive()
        if gw.agents.foes(AGGRO):
            return False
        foes = gw.agents.foes(EARSHOT, around=place)
        if foes:
            nearest = min(foes, key=gw.agents.player().distance_to)
            if gw.agents.foes_in_range(AREA, around=nearest) >= BALL:
                return True
    gw.warn("Waited too long for the foes to come together")
    return True


def is_crippled():
    return gw.agents.player().has_condition and gw.skills.has_effect("CRIPPLED")
