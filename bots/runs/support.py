"""What the chest runs Boreal and Tasca share: heroes who heal from the entrance, and getting free on the way to a chest.

Ported from src/runs/Boreal.au3 and src/runs/Tasca.au3 of BotsHub, by JackLinesMatthews and caustic-kronos, with Gahais,
Copyright 2025 caustic-kronos, Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw

# The only skill of each hero, in slot 1. Both work at any distance
SUPPORT = 1
MYSTIC_HEALING = 1527
CAUTERY_SIGNET = 1588

HEALING_PAUSE = 1
CURE_PAUSE = 5


class Support:
    """Takes the heroes in the order given. Leaves out those that did not join, and all of a team that the user has chosen
    instead: it may have other skills."""

    def __init__(self, healers, curers):
        skills = {hero.number: gw.skills.skillbar(hero.number)[SUPPORT - 1].skill for hero in gw.party.heroes()}
        healers = [hero for hero in healers if skills.get(hero) == MYSTIC_HEALING]
        curers = [hero for hero in curers if skills.get(hero) == CAUTERY_SIGNET]
        self.turns = [Turns(healers, HEALING_PAUSE), Turns(curers, CURE_PAUSE)]

    def stay_here(self):
        here = gw.agents.player()
        for turns in self.turns:
            for hero in turns.heroes:
                gw.party.flag_hero(hero, here)

    def cast(self):
        for turns in self.turns:
            turns.cast()


class Turns:
    def __init__(self, heroes, pause):
        self.heroes = heroes
        self.pause = pause
        self.next = 0
        self.cast_at = None

    def cast(self):
        if self.cast_at is not None and gw.now() - self.cast_at < self.pause:
            return
        for place in range(len(self.heroes)):
            turn = (self.next + place) % len(self.heroes)
            if gw.skills.is_recharged(SUPPORT, self.heroes[turn]):
                gw.skills.start_hero_skill(self.heroes[turn], SUPPORT)
                self.next = (turn + 1) % len(self.heroes)
                self.cast_at = gw.now()
                return


class ChestWalk:
    """For `while_walking`: does `each_step()`, and `get_free()` once the player has stood still for more than 10 steps."""

    def __init__(self, each_step, get_free):
        self.each_step = each_step
        self.get_free = get_free
        self.blocked = 0

    def __call__(self):
        self.each_step()
        if gw.agents.player().is_moving:
            self.blocked = 0
            return
        self.blocked += 1
        if self.blocked > 10:
            self.get_free()
