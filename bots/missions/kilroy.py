"""Fights through Kilroy's dungeon beside him with the fists, and runs past the last groups to the boss.

Whoever has no energy left is down there, and gets up with a skill of its own.

Ported from src/missions/Kilroy.au3 of BotsHub, by Ian, with Kronos, Copyright 2025 caustic-kronos, Apache License 2.0.
Changed: written in Python for Rust4GW.
"""

from math import tau
from random import uniform

import gw
from dungeon import ask_for, use
from gw import AREA, EARSHOT, NEARBY

QUEST = "KILROYS_PUNCH_OUT_EXTRAVAGANZA"
KILROY_IN_TOWN = (17280, -4850)
START_QUEST = 0x835803
ENTER_DUNGEON = 0x85
DUNGEON = "FRONIS_IRONTOES_LAIR"

# The skills that the quest gives
BLOCK, JAB, STRAIGHT_RIGHT, HOOK, UPPERCUT, HEADBUTT, COMBO_PUNCH, STAND_UP = range(1, 9)
# Each hit brings 25
ADRENALINE = {HOOK: 100, UPPERCUT: 250, HEADBUTT: 175}

KILROY = (-16730, -13230)
MEETING_POINT = (-15800, -14250)
GROUPS = [
    (-15000, -15500),
    (-11500, -16250),
    (-7500, -16250),
    (-4000, -16000),
    (-2100, -15000),
    (800, -14000),
]
# Past the foes there and in the arena: they cost too many deaths and too much time
CORRIDOR = [
    (1050, -14250),
    (2850, -16200),
    (3650, -16600),
    # Between the doors
    (4670, -16170),
    # Along the wall on the right
    (6200, -15850),
]
# Between the guards
PAST_GUARDS = [(6998, -16020), (7300, -16050), (10550, -16100), (11900, -16000)]
CHEST = (13270, -15950)

THERE = 2 * AREA
POINT_LIMIT = 120
CHEST_LIMIT = 30
CORRIDOR_LIMIT = 15
UP_LIMIT = 10
# Each time the player gets up, the game raises this. Too high, and it takes too long
MOST_ENERGY = 120
KILROY_LIMIT = 20
UNSTUCK_LIMIT = 20
STEPS = 4 + len(GROUPS)


def run(gw):
    gw.step(1, STEPS, "Preparing the quest")
    prepare_quest()
    gw.step(2, STEPS, "Entering the dungeon")
    gw.npc.talk(KILROY_IN_TOWN, dialogs=[ENTER_DUNGEON])
    gw.map.wait_for_map(DUNGEON)
    brawl = Brawl()
    gw.move.move_to(MEETING_POINT)
    gw.sleep_about(7.5)
    for number, group in enumerate(GROUPS, 1):
        gw.step(2 + number, STEPS, f"Group {number}")
        if not brawl.go_to(group):
            gw.warn("Could not get to this group. Going on with the next one")
    gw.step(STEPS - 1, STEPS, "Running to the boss")
    run_to_boss()
    fight_boss()
    gw.step(STEPS, STEPS, "Opening the chest")
    loot_chest()


# The quest


def prepare_quest():
    if gw.quests.has_reward(QUEST):
        gw.info("Taking the reward of the last run")
        answer = lambda: gw.quests.take_reward(QUEST)
        ask_for(KILROY_IN_TOWN, "take the reward", answer, lambda: not gw.quests.has_reward(QUEST))
        # Only then is there a new quest
        gw.travel.travel_to("BOREAL_STATION")
        gw.travel.travel_to("GUNNARS_HOLD")
    if not gw.quests.is_in_log(QUEST):
        ask_for(KILROY_IN_TOWN, "take the quest", take_quest, lambda: gw.quests.is_in_log(QUEST))


def take_quest():
    gw.npc.answer([START_QUEST])
    gw.quests.take(QUEST)


# Down and up again


def look_after_player():
    """Gets up again if the player is down. Raises Error if that is not possible, or if the player is dead."""
    if not gw.map.is_on(DUNGEON):
        raise gw.Error("the player is no longer in the dungeon")
    player = gw.agents.player()
    if not is_down(player):
        gw.agents.check_alive()
        return
    if player.max_energy > MOST_ENERGY:
        raise gw.Error("the player was knocked out too often to get up again")
    until = gw.now() + UP_LIMIT
    while not is_up(player):
        if gw.now() > until:
            gw.agents.check_alive()
            raise gw.Error("the player was knocked out and did not get up in time")
        gw.skills.start_skill(STAND_UP)
        gw.sleep(0.05)
        player = gw.agents.player()


def is_down(player):
    return player.energy <= 0.0001 * player.max_energy


def is_up(player):
    return player.energy >= 0.9999 * player.max_energy


# Fighting


def strike(target):
    """Uses the best skill that is ready."""
    gw.skills.start_skill(BLOCK)
    bar = gw.skills.skillbar()
    ready = lambda skill: bar[skill - 1].is_recharged
    full = lambda skill: bar[skill - 1].adrenaline >= ADRENALINE[skill]
    if full(HEADBUTT):
        skill = HEADBUTT
    elif full(UPPERCUT):
        skill = UPPERCUT
    # Not there in normal mode
    elif ready(COMBO_PUNCH):
        skill = COMBO_PUNCH
    elif ready(STRAIGHT_RIGHT):
        skill = STRAIGHT_RIGHT
    elif full(HOOK):
        skill = HOOK
    else:
        skill = JAB
    if not gw.skills.use_skill(skill, target):
        gw.sleep(0.05)


def fight(target):
    """Fights a foe, and whoever the game makes the target after it."""
    gw.agents.change_target(target)
    gw.sleep(0.05)
    while target is not None and target.allegiance == "foe" and not target.is_dead:
        strike(target)
        look_after_player()
        target = gw.agents.target()


class Brawl:
    """Stays close to Kilroy, who fights better."""

    def __init__(self):
        people = [agent for agent in gw.agents.all() if agent.allegiance == "npc" and not agent.is_dead]
        if not people:
            raise gw.Error("Kilroy is not there")
        self.id = min(people, key=lambda agent: agent.distance_to(KILROY)).id
        self.tried = set()

    def kilroy(self):
        return gw.agents.agent(self.id) or gw.agents.player()

    def foe(self):
        """The one nearest to Kilroy, if he is close to it."""
        foes = gw.agents.foes(EARSHOT, self.kilroy())
        return foes[0] if foes else None

    def go_to(self, point, open_chests=True, limit=POINT_LIMIT):
        """Fights on the way, and opens chests. False if something is in the way."""
        stuck = Stuck()
        until = gw.now() + limit
        gw.move.start(point)
        while gw.agents.player().distance_to(point) > THERE:
            if self.foe():
                self.fight_group()
                stuck = Stuck()
            player, kilroy = gw.agents.player(), self.kilroy()
            if gw.now() > until:
                if not gw.move.run_to(point, while_running=block, timeout=limit):
                    return False
            # Back to him only if the point can be reached from there
            elif player.distance_to(kilroy) > THERE and kilroy.distance_to(point) <= THERE:
                gw.move.start(kilroy)
            else:
                gw.move.start(point)
            gw.sleep_about(0.25)
            look_after_player()
            if stuck.is_stuck():
                if not get_unstuck(point):
                    return False
                stuck = Stuck()
            if open_chests:
                self.open_chests()
        self.wait_for_kilroy()
        return True

    def fight_group(self):
        while foe := self.foe():
            if foe.distance_to(gw.agents.player()) < NEARBY:
                fight(foe)
            else:
                gw.move.start(foe)
                gw.sleep_about(0.25)
            look_after_player()
        gw.sleep_about(0.5)
        gw.items.pick_up_items()

    def open_chests(self):
        if not gw.items.count_carried("LOCKPICK"):
            return
        for chest in gw.items.chests(EARSHOT):
            # Not twice, or it would walk for ever to one that it cannot reach
            if chest.id not in self.tried:
                self.tried.add(chest.id)
                gw.info("Going to a chest")
                if self.go_to(chest.position, open_chests=False, limit=CHEST_LIMIT):
                    gw.items.open_chests(EARSHOT)
                return

    def wait_for_kilroy(self):
        """He gets up again if somebody stands beside him."""
        until = gw.now() + KILROY_LIMIT
        while (kilroy := self.kilroy()).is_dead and gw.now() < until:
            gw.move.start(kilroy)
            gw.sleep_about(0.25)
            look_after_player()


class Stuck:
    """Counts how often the player did not get on."""

    def __init__(self):
        self.last = None
        self.count = 0

    def is_stuck(self):
        now = gw.agents.player().position
        if self.last is not None:
            self.count = self.count + 1 if now.distance_to(self.last) < 5 else max(0, self.count - 2)
        self.last = now
        return self.count >= 6


def get_unstuck(point):
    """Walks here and there until the player is somewhere else. False if that does not help."""
    start = gw.agents.player().position
    until = gw.now() + UNSTUCK_LIMIT
    while gw.now() < until:
        for middle in (gw.agents.player().position, gw.Position(*point)):
            gw.move.start(middle.towards(uniform(0, tau), 500))
            gw.sleep_about(1.5)
            look_after_player()
        if gw.agents.player().distance_to(start) >= AREA:
            return True
    return False


# The rest of the way


def block():
    look_after_player()
    gw.skills.start_skill(BLOCK)


def run_to_boss():
    # Whether it arrives does not matter: from some points it gets on all the same
    for point in CORRIDOR:
        gw.move.run_through(point, while_running=block, timeout=CORRIDOR_LIMIT, spread=0)
    for point in PAST_GUARDS:
        gw.move.run_to(point, precision=2, while_running=block, timeout=POINT_LIMIT)


def fight_boss():
    if not any(foe.is_boss for foe in gw.agents.foes()):
        raise gw.Error("the player did not get to the boss")
    # The one beside him first
    for is_boss in (False, True):
        foe = next((foe for foe in gw.agents.foes() if foe.is_boss == is_boss), None)
        if foe is not None:
            fight(foe)
    gw.items.pick_up_items()


def loot_chest():
    gw.move.run_to(CHEST, while_running=look_after_player, timeout=POINT_LIMIT)
    gw.sleep(2)
    # Twice, as a command can be lost
    for _ in range(2):
        use(CHEST, "The chest")
        gw.sleep_about(0.5)
        gw.items.pick_up_items()
