"""Kills the 12 groups of minotaurs in Prophet's Path.

Ported from src/farms/Minotaurs.au3 of BotsHub, by JackLinesMatthews and Gahais, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW.

Not built yet, and left out: picking up items, opening chests, the conset in hard mode and the summoning stone.
"""

import gw

PARTY_SIZE = 6

WAY_OUT = [(-17071, -1065), (-18069, -1026), (-18853, -444)]
EXIT = (-20100, -400)

GROUPS = [
    (18870, -6),
    (18828, 2201),
    (17106, 1459),
    (14424, 134),
    (10852, 1967),
    (10704, 6422),
    (9081, 7155),
    (8755, 10512),
    (12348, 10156),
    (7001, 8789),
    (5155, 8838),
    (2616, 7615),
]


def run(gw):
    # The player is in Augury Rock, and the mode is set: that is in the JSON file
    check_party()
    go_to_prophets_path()
    kill_minotaurs()


def check_party():
    try:
        gw.party.check_party_size(PARTY_SIZE)
    except gw.Error as problem:
        # As in the original, which says so and goes on
        gw.error(f"Party not set up correctly: {problem}")


def go_to_prophets_path():
    gw.info("Moving to Prophet's Path")
    # The original tries this again without end. Here a way out that does not work ends the run
    gw.move.follow(WAY_OUT)
    gw.travel.exit_to(EXIT, "PROPHETS_PATH")


def kill_minotaurs():
    for number, group in enumerate(GROUPS, start=1):
        gw.step(number, len(GROUPS), f"Minotaurs group {number}")
        ended = gw.move.walk_and_fight(group)
        # The original goes on to the next group here, and can call the run a success while the whole party is dead
        if ended == gw.Ended.PARTY_WIPED:
            raise gw.PartyWiped("the party was wiped")
        if ended == gw.Ended.MAP_CHANGED:
            raise gw.Error("the player left Prophet's Path")
