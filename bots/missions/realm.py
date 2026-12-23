"""What the Fissure of Woe and the Underworld have in common: the way in, staying alive, walking on after a problem, and quests.

Ported from lib/Utils.au3 of BotsHub, and from src/missions/FoW.au3, by TDawg, with Gahais, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW.
"""

from dataclasses import dataclass
from datetime import datetime, timedelta, timezone

import gw
from gw import ADJACENT

# The Pantheon bonus week comes back every nine weeks, and this one began on a Monday
PANTHEON_WEEK = datetime(2026, 8, 3, 15, tzinfo=timezone.utc)
ROTATION = timedelta(weeks=9)
ENTRY_FEE = 1000
ENTER = [0x85, 0x86]
KNEEL_TRIES = 3
KNEEL_PAUSE = 3

TALK_LIMIT = 60
REVIVE_LIMIT = 120


@dataclass
class Realm:
    """The realm of a god, which is entered at its statue or with a scroll."""

    map: str
    name: str
    god: str
    # Who appears at the statue and lets the party in
    servant: str
    scroll: str
    # For each outpost: the way to the statue, another one if the first is blocked, and where the servant appears
    statues: dict


FISSURE = Realm(
    map="THE_FISSURE_OF_WOE",
    name="the Fissure of Woe",
    god="Balthazar",
    servant="the champion of Balthazar",
    scroll="FOW_SCROLL",
    statues={
        "CHANTRY_OF_SECRETS": ([(-9900, 1000)], [(-10400, 770), (-9900, 1000)], (-9900, 1000)),
        "TEMPLE_OF_THE_AGES": (
            [(-2500, 18700)],
            [(-4650, 18700), (-3600, 18700), (-3100, 18000), (-2400, 18750)],
            (-2400, 18750),
        ),
    },
)
UNDERWORLD = Realm(
    map="THE_UNDERWORLD",
    name="the Underworld",
    god="Grenth",
    servant="the voice of Grenth",
    scroll="UW_SCROLL",
    statues={
        # The original has no other way here
        "TEMPLE_OF_THE_AGES": ([(-4170, 19759), (-4100, 19800)], [(-4100, 19800)], (-4100, 19800)),
        "CHANTRY_OF_SECRETS": ([(-9000, 3900)], [(-10130, 4450), (-9000, 3900)], (-9000, 3900)),
    },
)

# The realm of this run
inside = None


# The way in


def enter(realm, with_scroll):
    global inside
    inside = realm
    if with_scroll:
        enter_with_scroll(realm)
    else:
        enter_at_statue(realm)


def is_pantheon_week(now):
    return (now - PANTHEON_WEEK) % ROTATION < timedelta(weeks=1)


def enter_with_scroll(realm):
    gw.info(f"Using a scroll to enter {realm.name}")
    try:
        if not gw.items.use_item(realm.scroll):
            raise gw.Refused(f"there is no Passage Scroll to {realm.name} in the bags or in the storage chest")
    except gw.CommandLost as error:
        # Perhaps it was only slow. Another try could cost another scroll
        gw.warn(f"{error}")
    try:
        gw.map.wait_for_map(realm.map)
    except gw.Timeout:
        raise gw.Refused(f"the scroll did not lead into {realm.name}. Look whether it is used up") from None


def enter_at_statue(realm):
    if not is_pantheon_week(datetime.now(timezone.utc)):
        raise gw.Refused(
            "this is no Pantheon bonus week, so entering would cost 1 platinum. Nothing was spent. "
            "The variant with a scroll works in every week"
        )
    way, other_way, servant = next(places for outpost, places in realm.statues.items() if gw.map.is_on(outpost))
    gw.info(f"Going to the statue of {realm.god}")
    try:
        gw.move.follow(way)
    except gw.Interrupted:
        raise
    except gw.Error as error:
        gw.info(f"{error}. Trying another way")
    if gw.agents.player().distance_to(way[-1]) > ADJACENT:
        gw.move.follow(other_way)
    wait_for_servant(realm, servant)
    gold = gw.items.gold()
    gw.npc.talk(servant, dialogs=ENTER)
    try:
        gw.map.wait_for_map(realm.map)
    except gw.Timeout:
        raise gw.Error(f"could not enter {realm.name}. Perhaps this is no Pantheon bonus week") from None
    if gold - gw.items.gold() >= ENTRY_FEE:
        raise gw.Refused("entering has cost 1 platinum, so this is no Pantheon bonus week. No more gold is spent")


def wait_for_servant(realm, at):
    def is_there():
        return any(one.allegiance == "npc" and one.distance_to(at) <= ADJACENT for one in gw.agents.all())

    if is_there():
        return
    # The original kneels once. The command can be lost
    for _ in range(KNEEL_TRIES):
        gw.npc.kneel()
        try:
            gw.wait_until(realm.servant, KNEEL_PAUSE, is_there)
            return
        except gw.Timeout:
            pass
    raise gw.Refused(f"{realm.servant} did not appear. Nothing was spent")


# Consumables


def call_ally():
    gw.items.save_consumables([])
    gw.items.use_consumables()
    gw.items.save_consumables(["summoning_stone"])


# Staying alive. There is no shrine here: once the party is wiped, the run is over


def is_down():
    player = gw.agents.player()
    return player.is_dead or player.health <= 0


def check_party():
    """Raises what ends the run."""
    if not gw.map.is_on(inside.map):
        raise gw.Error(f"the party is no longer in {inside.name}")
    if gw.party.is_party_wiped():
        raise gw.PartyWiped(f"the party was wiped, and {inside.name} has no shrine to come back from")


def survive():
    """Waits until the heroes have revived the player. False if there was no need."""
    check_party()
    if not is_down():
        return False

    def is_up():
        check_party()
        return not is_down()

    gw.info("Waiting for the player to be revived")
    # From their flags they would not come
    gw.party.call_all_back()
    try:
        gw.wait_until("the revival", REVIVE_LIMIT, is_up)
    except gw.Timeout:
        raise gw.Error("the player died and was not revived") from None
    return True


def go_on_after(error):
    """As the original, the bot goes on when it was stuck or did not find something. Not after a wipe."""
    if isinstance(error, gw.Interrupted):
        raise error
    if isinstance(error, gw.PartyWiped):
        check_party()
        raise error
    has_died = survive()
    if not has_died:
        gw.warn(f"{error}. Going on")
    return has_died


# Walking and fighting


def fight_to(point, **options):
    try:
        if gw.move.walk_and_fight(point, **options) == gw.Ended.PARTY_WIPED:
            check_party()
        survive()
    except gw.Error as error:
        go_on_after(error)


def fight_along(points, **options):
    for point in points:
        fight_to(point, **options)


def move_along(points):
    for point in points:
        try:
            gw.move.move_to(point)
            check_party()
        except gw.Error as error:
            if go_on_after(error):
                fight_to(point)


def fight_here(**options):
    """True if the player had to be revived."""
    try:
        gw.fight.kill_foes(**options)
        return survive()
    except gw.Error as error:
        return go_on_after(error)


def use_chest(at):
    try:
        gw.items.use_object(at)
    except gw.Error as error:
        go_on_after(error)
    gw.sleep(2.5)
    gw.items.pick_up_items()


# Quests


def name_of(quest):
    return quest.replace("_", " ").title()


def talk_until(what, npc, answer, is_done):
    """False if it did not work in a minute. The original goes on then too."""
    until = gw.now() + TALK_LIMIT
    reason = "nothing came of it"
    while not is_done():
        if gw.now() > until:
            gw.warn(f"Could not {what}: {reason}. Going on")
            return False
        try:
            gw.npc.talk(npc)
            answer()
        except gw.Error as error:
            if isinstance(error, gw.Interrupted):
                raise
            reason = error
            survive()
    return True


def ask_about(npc, dialog):
    if dialog is not None:
        try:
            gw.npc.talk(npc, dialogs=[dialog])
        except gw.Error as error:
            go_on_after(error)


def take_quest(quest, npc, ask=None):
    """Whether it is in the log then."""
    if gw.quests.is_in_log(quest):
        gw.info(f"The quest {name_of(quest)} is in the log already")
        return True
    ask_about(npc, ask)
    return talk_until(
        f"take the quest {name_of(quest)}", npc, lambda: gw.quests.take(quest), lambda: gw.quests.is_in_log(quest)
    )


def take_reward(quest, npc, ask=None):
    if not gw.quests.has_reward(quest):
        gw.warn(f"There is no reward for the quest {name_of(quest)}")
        return
    ask_about(npc, ask)
    talk_until(
        f"take the reward of {name_of(quest)}",
        npc,
        lambda: gw.quests.take_reward(quest),
        lambda: not gw.quests.has_reward(quest),
    )


def work_on(quest, limit, work):
    """Does something again and again until the quest is done. Without it, the rest of the run is not possible."""
    until = gw.now() + limit
    while not gw.quests.has_reward(quest):
        if not gw.quests.is_in_log(quest):
            raise gw.Error(f"the quest {name_of(quest)} is not in the log, so the run cannot go on")
        if gw.now() > until:
            raise gw.Error(f"the quest {name_of(quest)} was not done after {limit // 60} minutes")
        work()
        survive()
