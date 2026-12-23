"""Runs through Zehlon Reach as a dervish, and kills the skales on the way.

Ported from src/farms/SkaleFins.au3 of BotsHub, by caustic-kronos, Copyright 2026 caustic-kronos, Apache License 2.0.
Changed: written in Python for Rust4GW.
"""

import gw
from gw import COMPASS, NEARBY, SPELLCAST, SPIRIT

WAY_OUT = [(4300, 4500), (4700, 4500)]
WAY_BACK = [(-19800, -20150), (-20000, -20150)]

# The skills of the build in the JSON file
DWARVEN_STABILITY = 1
PIOUS_RENEWAL = 2
PIOUS_HASTE = 3
DEATHS_CHARGE = 4
DARK_PRISON = 5
PIOUS_FURY = 6
EREMITES_ATTACK = 7
PIOUS_ASSAULT = 8

# They attack from far away
FRIGID_SKALE = 4422

NODES = [
    (-18200, -17800, "Moving"),
    (-20000, -16000, "Moving"),
    (-18500, -13000, "Group 1"),
    (-18000, -9500, "Group 2"),
    (-16500, -10000, "Moving"),
    (-13500, -9000, "Group 3"),
    (-9800, -12000, "Group 4"),
    (-9500, -9000, "Moving"),
    (-6000, -8000, "Boss Group"),
    (-6000, -7000, "Boss Group - end"),
]


def run(gw):
    gw.travel.leave_outpost(WAY_OUT, "ZEHLON_REACH", WAY_BACK)
    runner = Runner()
    # max_duration in the JSON file ends it if the player is stuck
    for number, (x, y, name) in enumerate(NODES, start=1):
        gw.step(number, len(NODES), name)
        while gw.agents.player().distance_to((x, y)) > NEARBY:
            if gw.agents.foes_in_range(SPELLCAST) > 0:
                fight()
            else:
                runner.speed_up()
                gw.items.open_chests(COMPASS, runner.walk_to_chest)
                gw.move.start((x, y))
                gw.sleep_about(1)
            gw.agents.check_alive()


class Runner:
    def __init__(self):
        self.hasted_at = None
        self.blocked = 0

    def speed_up(self):
        if self.hasted_at is not None and gw.now() - self.hasted_at <= 12:
            return
        gw.skills.use_skill(DWARVEN_STABILITY)
        gw.skills.use_skill(PIOUS_RENEWAL)
        gw.sleep(0.1)
        gw.skills.use_skill(PIOUS_HASTE)
        self.hasted_at = gw.now()

    def walk_to_chest(self):
        self.speed_up()
        if gw.agents.player().is_moving:
            self.blocked = 0
            return
        self.blocked += 1
        if self.blocked > 10:
            self.jump_away()

    def jump_away(self):
        for jump in (DEATHS_CHARGE, DARK_PRISON):
            if gw.skills.is_recharged(jump):
                foes = gw.agents.foes(SPELLCAST)
                if foes:
                    gw.skills.use_skill(jump, foes[-1])
                return


def fight():
    began_at = gw.agents.player().position
    frigid = [foe for foe in gw.agents.foes(SPIRIT) if foe.model == FRIGID_SKALE]
    target = next(iter(frigid or gw.agents.foes(SPELLCAST)), None)
    while target is not None:
        if target.model == FRIGID_SKALE:
            for jump in (DEATHS_CHARGE, DARK_PRISON):
                if gw.skills.is_recharged(jump):
                    gw.skills.force_skill(jump, target)
                    break
        kill(target)
        target = next(iter(gw.agents.foes(SPELLCAST, began_at)), None)

    gw.info("Picking up loot")
    gw.sleep_about(1)
    gw.items.pick_up_items()


def kill(target):
    looks = 0
    while target is not None and not target.is_dead and target.health > 0:
        if gw.skills.is_recharged(PIOUS_FURY):
            use_with_renewal(PIOUS_FURY)
            gw.sleep(0.1)
        elif gw.skills.is_recharged(EREMITES_ATTACK):
            use_with_renewal(EREMITES_ATTACK, target)
        elif gw.skills.is_recharged(PIOUS_ASSAULT):
            use_with_renewal(PIOUS_ASSAULT, target)
        else:
            gw.agents.attack(target)
            gw.sleep(0.5)
        gw.sleep(0.25)
        gw.agents.check_alive()
        looks += 1
        if looks > 15:
            # This one takes too long. Another one may be in the way
            target = next(iter(gw.agents.foes(SPELLCAST)), None)
            looks = 0
        else:
            target = gw.agents.agent(target)


def use_with_renewal(skill, target=None):
    gw.skills.use_skill(PIOUS_RENEWAL)
    gw.sleep(0.1)
    gw.skills.use_skill(skill, target)
