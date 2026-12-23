"""What Brightclaw and Wingstorm share: the way to a boss with a hero who makes the player faster, finding him, and his loot.

Ported from src/farms/Brightclaw.au3 of BotsHub, by caustic-kronos, with Gahais, Copyright 2025 caustic-kronos, and from
src/farms/Wingstorm.au3, by GitHub Copilot, Copyright 2026, both Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw

# The hero who makes the player faster, and the places of the skills for that. The builds of both bots have others there
HERO = 1
SPEED_1 = 1
SPEED_2 = 2

WALK_LIMIT = 60


def follow_path(path, near, turn, at_turn):
    """Runs along a path. At the point with the number `turn`, from 0, the hero makes the player faster again, and `at_turn()` is
    called."""
    gw.items.use_consumables()
    gw.party.unflag_hero(HERO)
    gw.sleep_about(0.25)
    gw.skills.start_hero_skill(HERO, SPEED_1, gw.agents.player())
    gw.sleep_about(0.25)
    gw.skills.start_hero_skill(HERO, SPEED_2, gw.agents.player())
    for number, point in enumerate(path):
        go_to(point, near, 10)
        if number == turn:
            gw.skills.start_hero_skill(HERO, SPEED_2, gw.agents.player())
            gw.sleep_about(0.2)
            at_turn()


def go_to(point, near, limit):
    """Goes to a point. If something is in the way, being `near` will do, and it is tried again for some seconds."""
    if not get_to(point, near, limit):
        raise gw.Error(f"did not get to {point}")


def get_to(point, near, limit):
    """The same. False if it does not get there."""
    if gw.move.run_to(point, 25, timeout=WALK_LIMIT):
        return True
    until = gw.now() + limit
    while gw.agents.player().distance_to(point) > near:
        if gw.now() > until:
            return False
        gw.move.run_to(point, 25, timeout=limit)
    return True


class Boss:
    """Remembers him, so that it is known when and where he died."""

    def __init__(self, model):
        self.model = model
        self.id = None
        self.last_at = None

    def look(self):
        """He, if he is alive and in sight."""
        me = gw.agents.player()
        found = [foe for foe in gw.agents.foes() if foe.model == self.model]
        boss = next((foe for foe in found if foe.id == self.id), None) or min(found, key=me.distance_to, default=None)
        if boss is not None:
            self.id = boss.id
            self.last_at = boss.position
        return boss

    def is_dead(self):
        """Whether he was seen dead. Someone who is gone was not."""
        boss = None if self.id is None else gw.agents.agent(self.id)
        if boss is None or not boss.is_dead:
            return False
        self.last_at = boss.position
        return True

    def pick_up_loot(self):
        if self.last_at is not None:
            get_to(self.last_at, 240, 5)
        gw.items.pick_up_items()
        gw.sleep_about(0.35)
        gw.items.pick_up_items()
        gw.agents.check_alive()


def use_hex(skill, target, energy):
    """Waits until it is cast: the original sends it again and again meanwhile. Whether it was used now or before."""
    if not gw.skills.is_recharged(skill):
        return True
    return gw.agents.player().energy >= energy and gw.skills.use_skill(skill, target)
