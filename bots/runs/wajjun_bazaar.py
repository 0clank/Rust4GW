"""Draws the foes along the quay of Wajjun Bazaar behind the player, and kills them with a scythe under two stances in turns.

Ported from src/runs/WajjunBazar.au3 of BotsHub, Copyright 2025 caustic-kronos, Apache License 2.0. Changed: written in Python
for Rust4GW.
"""

import gw
from gw import EARSHOT

WAY_OUT = [(13359, 16665), (12895, 16466), (12303, 16005), (11839, 15560), (11575, 15328), (11350, 15100)]
ALONG_THE_QUAY = [
    (11068, 14779),
    (10752, 14338),
    (10352, 13884),
    (9744, 13768),
    (9130, 13782),
    (8543, 13973),
    (8351, 14092),
    (8212, 14087),
    (8004, 14100),
    (7830, 14253),
    (7687, 14285),
    (7471, 14318),
    (7018, 14427),
    (6435, 14387),
    (6173, 14601),
    (6385, 14995),
    (6739, 15268),
    (6997, 15421),
]

# The skills of the build in the JSON file
ESCAPE = 1
LIGHTNING_REFLEXES = 2
YOU_ARE_ALL_WEAKLINGS = 3
GRENTHS_AURA = 4
CRIPPLING_VICTORY = 5
REAP_IMPURITIES = 6
MENTAL_BLOCK = 7
DWARVEN_STABILITY = 8

COSTS = {
    ESCAPE: 5,
    LIGHTNING_REFLEXES: 10,
    YOU_ARE_ALL_WEAKLINGS: 5,
    GRENTHS_AURA: 10,
    MENTAL_BLOCK: 10,
    DWARVEN_STABILITY: 5,
}
EFFECTS = {
    ESCAPE: "ESCAPE",
    LIGHTNING_REFLEXES: "LIGHTNING_REFLEXES",
    MENTAL_BLOCK: "MENTAL_BLOCK",
    DWARVEN_STABILITY: "DWARVEN_STABILITY",
}
# As the original has them. It most likely means strikes, which the game counts as 25 each
ADRENALINE = {CRIPPLING_VICTORY: 6, REAP_IMPURITIES: 5}

KILL_LIMIT = 120
# In the fight, the next stance begins this much before the last one ends
EARLIER = 0.45
# Points of health
LOW_HEALTH = 200


def run(gw):
    gw.travel.leave_outpost(WAY_OUT, "WAJJUN_BAZAAR")
    stances = Stances()
    gw.step(1, 3, "Drawing the foes along the quay")
    for skill in (DWARVEN_STABILITY, MENTAL_BLOCK, ESCAPE):
        renew(skill)
        gw.sleep_about(0.08)
    for point in ALONG_THE_QUAY:
        stay_alive(stances)
        gw.move.run_to(point)
        stay_alive(stances)
    gw.agents.check_alive()
    if gw.agents.foes_in_range(EARSHOT) == 0:
        raise gw.Error("no foes have followed")
    gw.step(2, 3, "Killing them")
    kill(stances)
    gw.step(3, 3, "Picking up loot")
    gw.items.pick_up_items()
    gw.agents.check_alive()


def use(skill, target=None):
    if gw.skills.is_recharged(skill) and gw.agents.player().energy >= COSTS[skill]:
        return gw.skills.use_skill(skill, target)
    return False


def renew(skill):
    if not gw.skills.has_effect(EFFECTS[skill]):
        use(skill)


def stay_alive(stances):
    health = gw.agents.player().health_points
    if health is not None and health < LOW_HEALTH:
        use(GRENTHS_AURA)
    stances.take_turns()


class Stances:
    """Escape and Lightning Reflexes in turns, as one stance ends the other."""

    def __init__(self):
        self.last = ESCAPE

    def take_turns(self, earlier=0):
        left = {stance: gw.skills.effect_time_left(EFFECTS[stance]) for stance in (ESCAPE, LIGHTNING_REFLEXES)}
        active = [stance for stance in left if left[stance] > 0]
        if len(active) == 1:
            self.last = active[0]
        if left[self.last] > earlier:
            return
        other = LIGHTNING_REFLEXES if self.last == ESCAPE else ESCAPE
        if use(other):
            self.last = other


def kill(stances):
    until = gw.now() + KILL_LIMIT
    while gw.agents.foes_in_range(EARSHOT) > 0:
        gw.agents.check_alive()
        if gw.now() > until:
            raise gw.Error("some foes still live, but the time is over")
        foe = next(iter(gw.agents.foes()), None)
        if foe is not None:
            keep_up(foe)
            stances.take_turns(EARLIER)
            gw.agents.change_target(foe)
            gw.agents.attack(foe)
            stances.take_turns(EARLIER)
            keep_up(foe)
            strike(foe)
            stances.take_turns(EARLIER)
            keep_up(foe)
        gw.sleep_about(0.04)
    gw.agents.check_alive()


def keep_up(foe):
    use(YOU_ARE_ALL_WEAKLINGS, foe)
    renew(DWARVEN_STABILITY)
    renew(MENTAL_BLOCK)
    use(GRENTHS_AURA)


def strike(foe):
    if has_adrenaline(CRIPPLING_VICTORY):
        gw.skills.use_skill(CRIPPLING_VICTORY, foe)
        gw.sleep_about(0.06)
        if has_adrenaline(REAP_IMPURITIES):
            gw.skills.use_skill(REAP_IMPURITIES, foe)


def has_adrenaline(skill):
    slot = gw.skills.skillbar()[skill - 1]
    return slot.is_recharged and slot.adrenaline >= ADRENALINE[skill]
