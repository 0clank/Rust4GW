"""Runs through Pongmei Valley as an assassin, past all foes, and opens the chests on the way.

Ported from src/runs/PongmeiSin.au3 of BotsHub, by caustic-kronos, with Gahais and GitHub Copilot, Copyright 2025
caustic-kronos, Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import math

import gw
import pongmei
from support import Support, foe_behind

# In the build of the JSON file, the other skills are at the same places as those of the dervish
DWARVEN_STABILITY = 1
DASH = 2
DARK_ESCAPE = 3

# Dark Escape comes this long after Dash, and Dash this long after Dark Escape
AFTER_DASH = 3
AFTER_DARK_ESCAPE = 16
# Points of health. Below them it uses Heart of Shadow, also if nothing is in the way
LOW_HEALTH = 100


def run(gw):
    pongmei.run_through_valley(Runner)


class Runner(pongmei.Runner):
    def __init__(self):
        self.support = Support()
        self.support.stay_here()
        self.dash_at = math.inf
        self.dark_escape_at = -math.inf

    def each_step(self):
        self.support.cast()

    def speed_up(self):
        if gw.agents.player().energy < 5:
            return
        if gw.skills.is_recharged(DARK_ESCAPE) and gw.now() - self.dash_at >= AFTER_DASH:
            use_longer(DARK_ESCAPE)
            self.dark_escape_at = gw.now()
        elif gw.skills.is_recharged(DASH) and gw.now() - self.dark_escape_at >= AFTER_DARK_ESCAPE:
            use_longer(DASH)
            self.dash_at = gw.now()

    def is_dying(self):
        health = gw.agents.player().health_points
        return health is not None and health < LOW_HEALTH

    def find_behind(self, point):
        return foe_behind(point)


def use_longer(stance):
    gw.skills.use_skill(DWARVEN_STABILITY)
    gw.sleep_about(0.03)
    gw.skills.use_skill(stance)
