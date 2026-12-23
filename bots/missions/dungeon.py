"""What the dungeon bots next to this file have in common: going on after a wipe, quests, keys, doors and the end.

Ported from src/missions/Froggy.au3 and src/missions/SoO.au3 of BotsHub, by TDawg, with Gahais, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import LONGBOW

# This close to its end, a part of the way is done
THERE = LONGBOW
TALK_LIMIT = 60
KEY_LIMIT = 20
REVIVE_LIMIT = 120
# How often a part may fail without a wipe. The original goes on until the time of the run is over
TRIES = 5
# A dungeon ends about three minutes after its chest has appeared
END_LIMIT = 5 * 60
BLESSING = 0x84

# As the original: green weapons stay on the ground
LEAVE = ["green"]


class PlayerDied(gw.Error):
    """The player was dead, and may live again already."""


def fight_to(point, **options):
    ended = gw.move.walk_and_fight(point, leave=LEAVE, **options)
    if ended == gw.Ended.PARTY_WIPED:
        raise gw.PartyWiped("the party was wiped")


def fight_along(points, **options):
    for point in points:
        fight_to(point, **options)


def is_down():
    player = gw.agents.player()
    return player.is_dead or player.health <= 0


def is_near(point, distance=THERE):
    return gw.agents.player().distance_to(point) <= distance


class Dungeon:
    """Does the parts of a run, each again until it is done.

    `before_try` is called before each try, `after_death` when the player lives again, and `after_wipe` too if the whole
    party was dead. All may raise Error to give up."""

    def __init__(self, before_try, after_wipe=lambda: None, after_death=lambda: None):
        self.before_try = before_try
        self.after_death = after_death
        self.after_wipe = after_wipe

    def clear(self, floor, points, walk=None, **limits):
        """Goes along the points until the player is at the last one. After a wipe it begins again, coming from the shrine.

        `walk` replaces the simple way along the points."""
        walk = walk or (lambda: fight_along(points))
        problem = f"the party does not get to {points[-1]}"
        self.repeat(floor, problem, lambda: is_near(points[-1]), walk, **limits)

    def repeat(self, floor, problem, is_done, walk, reason="the time for the way was over", tries=TRIES, limit=None, most=None):
        """Calls `walk` until `is_done` says yes. `problem` and `reason` are for the text if that does not happen.

        `tries` counts those that failed without a wipe, `most` all of them. `limit` is in seconds."""
        began = gw.now()
        failures = passes = 0
        while not is_done():
            self.before_try()
            if limit and gw.now() - began > limit:
                raise gw.Error(f"{problem}, and {limit // 60} minutes are over")
            if most and passes >= most:
                raise gw.Error(f"{problem}, after {passes} tries")
            passes += 1
            why = reason
            try:
                walk()
                if is_done():
                    return
            except gw.Error as error:
                if self.recover(floor, error):
                    continue
                why = error
            failures += 1
            if failures >= tries:
                raise gw.Error(f"{problem}: {why}")
            gw.warn(f"{why}. Going this part of the way again")

    def recover(self, floor, error):
        """Waits until the player lives again. False if the player is alive. Raises what cannot be tried again."""
        if isinstance(error, gw.Interrupted):
            raise error
        if not is_down() and not isinstance(error, (gw.PartyWiped, PlayerDied)):
            if not gw.map.is_on(floor):
                raise error
            return False
        is_wipe = isinstance(error, gw.PartyWiped) or gw.party.is_party_wiped()
        gw.info("Waiting for the player to be revived")
        try:
            gw.wait_until("the revival", REVIVE_LIMIT, lambda: not is_down())
        except gw.Timeout:
            raise gw.Error("the player died and was not revived") from None
        if not gw.map.is_on(floor):
            raise gw.Error("the party was defeated and is no longer in the dungeon")
        # They may still stand where they fought
        gw.party.call_all_back()
        self.after_death()
        if is_wipe:
            self.after_wipe()
            gw.info("The party was wiped, going on from the shrine")
        else:
            gw.info("The player was dead, going on from here")
        return True


# People


def ask_for(npc, what, answer, is_done):
    """Talks to an NPC and calls `answer`, again and again until it is done."""
    until = gw.now() + TALK_LIMIT
    while not is_done():
        if gw.now() > until:
            raise gw.Error(f"could not {what}")
        gw.npc.talk(npc)
        try:
            answer()
        except gw.CommandLost as error:
            gw.info(f"{error}. Asking again")


def take_reward(quest, name, npc, in_front_of_npc):
    gw.move.move_to(in_front_of_npc)
    if gw.quests.has_reward(quest):
        gw.info("Taking the reward of the quest")
        answer = lambda: gw.quests.take_reward(quest)
        ask_for(npc, f"take the reward of {name}", answer, lambda: not gw.quests.has_reward(quest))


def take_blessing(npc, near=None):
    """False if there was none."""
    gw.info("Getting the blessing")
    if near:
        gw.move.move_to(near)
    try:
        gw.npc.talk(npc, dialogs=[BLESSING])
    except gw.Error as error:
        if isinstance(error, gw.Interrupted) or is_down():
            raise
        gw.warn(f"No blessing: {error}")
        return False
    return True


# Keys, doors and chests


def use(at, what, times=1, log=gw.warn):
    """Uses an object. That it cannot be used only goes to the log."""
    try:
        gw.items.use_object(at, times)
    except gw.Error as error:
        if isinstance(error, gw.Interrupted) or is_down():
            raise
        log(f"{what}: {error}")


def find_key(boss):
    """Picks up the dungeon key, and looks for it where its boss died. False if there is none."""
    if gw.items.pick_up_dungeon_keys():
        return True
    gw.warn("There is no dungeon key in the bags yet, looking where the boss of the key died")
    until = gw.now() + KEY_LIMIT
    while gw.now() < until:
        gw.move.move_to(boss)
        if gw.items.pick_up_dungeon_keys():
            return True
        gw.sleep_about(0.5)
    gw.warn("The dungeon key is still missing, so its door may stay closed")
    return False


def finish(outside, take_reward):
    """Waits until the dungeon is over, and takes the reward."""
    gw.info("Waiting for the end of the dungeon")
    try:
        gw.map.wait_for_map(outside, END_LIMIT)
        take_reward()
    except gw.Interrupted:
        raise
    except gw.Error as error:
        # The next run takes it before it does anything else
        gw.warn(f"The reward of the quest is left for the next run: {error}")
