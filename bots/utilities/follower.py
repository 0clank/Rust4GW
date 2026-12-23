"""Follows another player of the party, fights and loots next to them.

Ported from src/utilities/Follower.au3 of BotsHub, by caustic-kronos and Gahais, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import NEARBY, SPELLCAST

# How close foes, chests and items have to be. The same is in the JSON file for fights
RANGE = 1010
# A fight is left when the leader is further away
LEASH = SPELLCAST - 200

# The original waits without end
LIMIT_OUTSIDE = 10 * 60
LIMIT_IN_OUTPOST = 30 * 60
# The run ends well before it would be given up
LAST_SECONDS = 60


def run(gw):
    follower = Follower()
    while gw.time_left() > LAST_SECONDS:
        try:
            pause = follower.step()
        except (gw.NotLoaded, gw.Unreadable, gw.Interrupted, gw.PartyWiped) as reason:
            # The map changes whenever the leader wants, and a dead player waits for the others
            gw.debug(f"Looking again: {reason}")
            pause = 1
        gw.sleep(pause)
    gw.info("This run has reached its longest time")


class Follower:
    def __init__(self):
        self.map = None
        self.leader = None
        self.has_resigned = False
        self.is_waiting_for = None
        self.seen_at = gw.now()

    def step(self):
        """Does what is to be done now, and gives the seconds until the next time."""
        gw.map.wait_loaded()
        here = gw.map.id()
        if here != self.map:
            self.map = here
            self.leader = None
            self.has_resigned = False
            self.seen_at = gw.now()
        if not gw.map.is_explorable():
            self.wait_for("the party to leave the outpost", LIMIT_IN_OUTPOST)
            return 1

        leader = self.find_leader()
        if self.leader is None:
            self.wait_for("another player of the party", LIMIT_OUTSIDE)
            return 1
        if not self.has_resigned:
            gw.info("Resigning now, so that the others can end this at any time")
            gw.party.resign()
            self.has_resigned = True
            gw.sleep_about(0.5)
        if leader is None:
            self.wait_for("the leader to come back into sight", LIMIT_OUTSIDE)
        else:
            self.is_waiting_for = None
            self.seen_at = gw.now()

        if not gw.agents.player().is_dead:
            if self.is_close(NEARBY):
                fight_and_loot(self)
            leader = self.find_leader()
            if leader is not None:
                gw.move.follow_player(leader)
        return 1

    def find_leader(self):
        """The leader as an agent, None if out of sight. It stays the same player on the whole map."""
        players = gw.party.other_players()
        if self.leader is None and players:
            self.leader = players[0].id
        return next((player for player in players if player.id == self.leader), None)

    def is_close(self, distance):
        # Without a leader in sight, it fights where it stands
        leader = self.find_leader()
        return leader is None or gw.agents.player().distance_to(leader) < distance

    def wait_for(self, what, limit):
        if self.is_waiting_for != what:
            self.is_waiting_for = what
            gw.info(f"Waiting for {what}")
        if gw.now() - self.seen_at > limit:
            raise gw.Error(f"there was nobody to follow for {limit // 60} minutes: still waiting for {what}")


def fight_and_loot(follower):
    if gw.agents.foes_in_range(RANGE) > 0:
        gw.fight.kill_foes(until=lambda: not follower.is_close(LEASH))
    if gw.items.chests(RANGE):
        gw.items.open_chests(RANGE)
    gw.items.pick_up_items(RANGE)
