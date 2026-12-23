"""What the chest runs share: leaving the outpost, heroes who heal from the entrance, and getting free on the way.

Ported from src/runs/Boreal.au3, Tasca.au3 and BarbarousShore.au3 of BotsHub, by JackLinesMatthews and caustic-kronos, with
Gahais and GitHub Copilot, Copyright 2025 caustic-kronos, Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import SPELLCAST

# The only skill of each hero, in slot 1. Both work at any distance
SUPPORT = 1
MYSTIC_HEALING = 1527
CAUTERY_SIGNET = 1588

HEALING_PAUSE = 1
CURE_PAUSE = 5

# Places in the list of heroes: Melonni, Kahmu, MOX and Tahlkora, then General Morgahn, Master of Whispers and Olias. The runs
# with seven heroes all have the same ones
HEALERS = [2, 1, 3, 4]
CURERS = [5, 6, 7]

# From this far away it goes back once, so that the next runs begin at the exit
FAR_AWAY = 1500


def check_lockpicks():
    """The original only looks once it is outside."""
    if gw.items.count_carried("LOCKPICK") == 0:
        raise gw.Refused("there are no lockpicks to open chests")


def leave_outpost(way, area, back):
    """As `gw.travel.leave_outpost`, but along `way` from its point that is nearest to the player: it can be long, and the player
    begins at its end after the first run."""
    outpost = gw.map.id()
    is_far = gw.agents.player().distance_to(way[-1]) > FAR_AWAY
    gw.travel.leave_outpost(rest_of(way), area)
    if is_far:
        gw.info("Going back once, so that the next runs begin at the exit")
        gw.travel.leave_outpost(back, outpost)
        gw.travel.leave_outpost(rest_of(way), area)


def can_use(skill, energy):
    return gw.agents.player().energy >= energy and gw.skills.is_recharged(skill)


def rest_of(way):
    me = gw.agents.player()
    return way[min(range(len(way)), key=lambda place: me.distance_to(way[place])) :]


class Support:
    """Takes the heroes in the order given. Leaves out those that did not join, and all of a team that the user has chosen
    instead: it may have other skills."""

    def __init__(self, healers=HEALERS, curers=CURERS):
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


def others_near():
    """Those that a skill can reach: foes, the own party and anybody else."""
    me = gw.agents.player()
    return [
        agent
        for agent in gw.agents.all()
        if agent.kind == "living"
        and not agent.is_dead
        and not agent.is_spirit
        and 0 < me.distance_to(agent) <= SPELLCAST
    ]


def somebody_behind(point):
    """The one who stands most in the back of the player, a foe or one of the party. Heart of Shadow leads away from there. None
    for the player."""
    return most_behind(point, others_near())


def foe_behind(point):
    """The same, but only a foe."""
    return most_behind(point, gw.agents.foes(SPELLCAST))


def most_behind(point, agents):
    me = gw.agents.player()
    x, y = me.position
    way = me.distance_to(point)
    if way == 0:
        return None

    def ahead(agent):
        # 1 is straight ahead, -1 is straight behind
        along = (agent.position.x - x) * (point[0] - x) + (agent.position.y - y) * (point[1] - y)
        return along / way / me.distance_to(agent)

    return min((agent for agent in agents if me.distance_to(agent) > 0), key=ahead, default=None)
