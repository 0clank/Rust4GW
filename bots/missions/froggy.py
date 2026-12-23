"""Clears both floors of Bogroot Growths, kills the boss and opens the chest at the end.

Ported from src/missions/Froggy.au3 of BotsHub, by TDawg, with Gahais, Copyright 2025 caustic-kronos, Apache License 2.0.
Changed: written in Python for Rust4GW.
"""

import gw
from gw import LONGBOW, SPELLCAST

SWAMP = "SPARKFLY_SWAMP"
FLOOR_1 = "BOGROOT_GROWTHS_LVL_1"
FLOOR_2 = "BOGROOT_GROWTHS_LVL_2"
STEPS = 10

# The original has another quest as a choice, Tekk's War: "TEKKS_WAR" from the NPC at (12500, 22648), with 0x833905
QUEST = "GIRIFFS_WAR"
QUEST_NPC = (12308, 22836)
FIRST_STEP = 0x832205
IN_FRONT_OF_NPC = (12061, 22485)
TALK_LIMIT = 60
BLESSING = 0x84

# This close to its end, a part of the way is done
THERE = LONGBOW
BOSS_RANGE = SPELLCAST + 300
KEY_BOSS = (16841, -5619)
DOOR = (17888, -6243)
KEY_LIMIT = 20
CHEST = (15086, -19132)

REVIVE_LIMIT = 120
# With so many of the party at the worst death penalty after a wipe, the run is given up
WORST_MORALE = -60
MOST_WEAK = 4
# How often a part may fail without a wipe. The original goes on until the time of the run is over
TRIES = 5
BOSS_TRIES = 12
BOSS_TIME = 4 * 60
# The dungeon ends about three minutes after its chest has appeared
END_LIMIT = 5 * 60

# As the original: green weapons stay on the ground
LEAVE = ["green"]


def run(gw):
    # A conset is only used up inside the dungeon, and the stone only at the boss
    gw.items.save_consumables(["conset", "summoning_stone"])
    go_to_dungeon()
    gw.step(3, STEPS, "Taking the quest")
    renew_quest()
    gw.items.save_consumables(["summoning_stone"])
    clear_floor_1()
    clear_floor_2()
    kill_boss()
    gw.step(10, STEPS, "Opening the chest")
    open_chest()
    finish()


def go_to_dungeon():
    gw.step(1, STEPS, "Leaving for Sparkfly Swamp")
    gw.travel.leave_outpost([(-10018, -21892), (-9550, -20400), (-9451, -19766)], SWAMP)
    gw.step(2, STEPS, "Way to Bogroot Growths")
    clear(SWAMP, [(-4559, -14406), (-5204, -9831), (-928, -8699), (4200, -4897), (4671, 7094)])
    clear(SWAMP, [(11025, 11710), (14624, 19314), (14650, 19417), (12280, 22585)])


# The quest


def renew_quest():
    """Takes the reward of the last run, renews the quest by going into the dungeon and out again, and takes it anew."""
    take_reward()
    enter_dungeon()
    gw.info("Leaving the dungeon again, so that the quest can be taken anew")
    gw.move.move_to((14876, 632))
    gw.travel.exit_to((14700, 450), SWAMP)
    gw.move.move_to(IN_FRONT_OF_NPC)
    if gw.quests.is_in_log(QUEST):
        gw.info("The quest is in the log already")
    else:
        ask_for("take the quest Giriff's War", gw.quests.take, lambda: gw.quests.is_in_log(QUEST))
    # Its first step is to talk to him once more
    for _ in range(2):
        gw.npc.talk(QUEST_NPC, dialogs=[FIRST_STEP])
    enter_dungeon()


def take_reward():
    gw.move.move_to(IN_FRONT_OF_NPC)
    if gw.quests.has_reward(QUEST):
        gw.info("Taking the reward of the quest")
        ask_for("take the reward of Giriff's War", gw.quests.take_reward, lambda: not gw.quests.has_reward(QUEST))


def ask_for(what, answer, is_done):
    until = gw.now() + TALK_LIMIT
    while not is_done():
        if gw.now() > until:
            raise gw.Error(f"could not {what}")
        gw.npc.talk(QUEST_NPC)
        try:
            answer(QUEST)
        except gw.CommandLost as error:
            gw.info(f"{error}. Asking again")


def enter_dungeon():
    gw.move.follow([(12228, 22677), (12470, 25036), (12968, 26219)])
    gw.travel.exit_to((13097, 26393), FLOOR_1)


# Walking and fighting


def fight_to(point, **options):
    ended = gw.move.walk_and_fight(point, leave=LEAVE, **options)
    if ended == gw.Ended.PARTY_WIPED:
        raise gw.PartyWiped("the party was wiped")


def fight_along(points):
    for point in points:
        fight_to(point)


def clear(floor, points, walk=None):
    """Goes along the points until the player is at the last one. After a wipe it begins again, coming from the shrine.

    `walk` replaces the simple way along the points."""
    walk = walk or (lambda: fight_along(points))
    failures = 0
    while gw.agents.player().distance_to(points[-1]) > THERE:
        gw.items.raise_morale()
        reason = "the time for the way was over"
        try:
            walk()
            if gw.agents.player().distance_to(points[-1]) <= THERE:
                return
        except gw.Error as error:
            if recover(floor, error):
                continue
            reason = error
        failures += 1
        if failures >= TRIES:
            raise gw.Error(f"the party does not get to {points[-1]}: {reason}")
        gw.warn(f"{reason}. Going this part of the way again")


def is_down():
    player = gw.agents.player()
    return player.is_dead or player.health <= 0


def recover(floor, error):
    """Waits until the player lives again. False if the player is alive. Raises what cannot be tried again."""
    if isinstance(error, gw.Interrupted):
        raise error
    if not is_down() and not isinstance(error, gw.PartyWiped):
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
    if is_wipe:
        check_party()
        gw.info("The party was wiped, going on from the shrine")
    return True


def check_party():
    morale = [gw.party.morale()] + [gw.party.morale(hero.number) for hero in gw.party.heroes()]
    weak = sum(one <= WORST_MORALE for one in morale)
    if weak >= MOST_WEAK:
        raise gw.Error(f"the party was wiped too often: {weak} have a death penalty of 60 %")


def take_blessing(near, npc):
    gw.info("Getting the blessing")
    gw.move.move_to(near)
    try:
        gw.npc.talk(npc, dialogs=[BLESSING])
    except gw.Error as error:
        if is_down():
            raise
        gw.warn(f"No blessing: {error}")


# The first floor


def clear_floor_1():
    gw.step(4, STEPS, "First floor: nettles cave")

    def to_cave_exit():
        fight_along([(17619, 2687), (18168, 4788), (18880, 7749)])
        take_blessing((19063, 7875), (19058, 7952))
        fight_along([(13080, 7822), (9946, 6963), (6078, 4483)])

    clear(FLOOR_1, [(6078, 4483)], to_cave_exit)

    gw.step(5, STEPS, "First floor: frog cave and last cave")
    clear(FLOOR_1, [(4960, 1984), (3567, -278), (1763, -607), (224, -2238), (-1175, -4994), (-115, -8569), (-1501, -8590)])

    def through_last_cave():
        fight_along([(-115, -8569), (1966, -11018), (5775, -12761), (6125, -15820)])
        gw.move.move_to((7171, -17934))

    clear(FLOOR_1, [(7171, -17934)], through_last_cave)
    gw.move.move_to((7171, -17934))
    gw.travel.exit_to((7600, -19100), FLOOR_2)


# The second floor


def clear_floor_2():
    gw.step(6, STEPS, "Second floor: incubus cave")
    to_cave = [(-10931, -4584), (-10121, -3175), (-9646, -1005), (-8548, 601), (-7217, 3353), (-8229, 5519)]
    through_cave = [(-9434, 8479), (-8182, 10187), (-6440, 11526), (-3963, 10050), (-1992, 11950), (-719, 11140)]

    def through_incubus_cave():
        take_blessing((-11072, -5522), (-11055, -5533))
        fight_along(to_cave + through_cave)

    clear(FLOOR_2, through_cave, through_incubus_cave)
    gw.step(7, STEPS, "Second floor: beetles")
    clear(FLOOR_2, [(3130, 12731), (3535, 13860), (5717, 13357), (6945, 9820), (8117, 7465), (8398, 4358)])
    gw.step(8, STEPS, "Second floor: key and door")
    clear(FLOOR_2, [(19597, -11553)], Door().walk)


class Door:
    """The way through the door to the boss. It can take several tries, and the key is gone after the first."""

    def __init__(self):
        self.had_key = False

    def walk(self):
        fight_along([(9829, -1175), (10932, -5203), (13305, -6475), KEY_BOSS])
        gw.sleep_about(0.5)
        gw.items.pick_up_items(leave=LEAVE)
        has_key = self.get_key()
        self.had_key = self.had_key or has_key
        gw.agents.check_alive()
        if has_key or not self.had_key:
            self.open()
        try:
            fight_along([(18363, -8696), (16631, -11655), (19122, -12284), (19597, -11553)])
        except gw.Error as error:
            if isinstance(error, (gw.PartyWiped, gw.Interrupted)) or is_down():
                raise
            why = "did not open" if self.had_key else "did not open, as the key of its boss was not found"
            raise gw.Error(f"{error}. Perhaps the door to the boss {why}") from None

    def get_key(self):
        has_key = gw.items.pick_up_dungeon_keys()
        if has_key or self.had_key:
            return has_key
        gw.warn("There is no dungeon key in the bags yet, looking where the boss of the key died")
        until = gw.now() + KEY_LIMIT
        while gw.now() < until:
            gw.move.move_to(KEY_BOSS)
            if gw.items.pick_up_dungeon_keys():
                return True
            gw.sleep_about(0.5)
        gw.warn("The dungeon key is still missing, so the door to the boss may stay closed")
        return False

    def open(self):
        gw.info("Opening the door")
        # Several times, to be sure
        for _ in range(3):
            gw.move.move_to(DOOR)
            for _ in range(2):
                gw.sleep_about(0.5)
                try:
                    gw.items.use_object(DOOR)
                except gw.Error as error:
                    # Perhaps it is open already
                    if isinstance(error, gw.Interrupted) or is_down():
                        raise
                    gw.info(f"The door: {error}")
            gw.sleep_about(0.5)


# The boss


def kill_boss():
    gw.step(9, STEPS, "Second floor: boss")
    began = gw.now()
    tries = 0
    while not gw.quests.has_reward(QUEST):
        tries += 1
        if tries > BOSS_TRIES and gw.now() - began > BOSS_TIME:
            raise gw.Error("the boss area was cleared again and again, but the quest Giriff's War is not done")
        gw.items.save_consumables(["summoning_stone"])
        gw.items.raise_morale()
        try:
            for point in [(17494, -14149), (14641, -15081), (13934, -17384)]:
                fight_to(point, range=BOSS_RANGE)
            gw.items.save_consumables([])
            fight_to((14365, -17681), range=BOSS_RANGE, until=keep_ally)
            for point in [(15286, -17662), (15804, -19107)]:
                fight_to(point, range=BOSS_RANGE, flag_heroes=True, until=keep_ally)
        except gw.Error as error:
            if recover(FLOOR_2, error):
                tries = 0
            else:
                gw.warn(f"{error}. Trying the boss again")
        gw.sleep_about(0.25)


def keep_ally():
    """Calls another ally as soon as that is possible. Never ends the fight."""
    if not gw.quests.has_reward(QUEST):
        gw.items.use_consumables()
    return False


def open_chest():
    gw.items.save_consumables(["conset", "summoning_stone"])
    gw.move.follow([(15910, -19134), (15329, -18948), CHEST])
    # Twice, to be sure of what falls out
    for _ in range(2):
        try:
            gw.items.use_object(CHEST)
        except gw.Error as error:
            gw.warn(f"The chest at the end: {error}")
        gw.sleep_about(2.5)
        gw.items.pick_up_items(leave=LEAVE)
        gw.sleep_about(5)


def finish():
    gw.info("Waiting for the end of the dungeon")
    try:
        gw.map.wait_for_map(SWAMP, END_LIMIT)
        take_reward()
    except gw.Interrupted:
        raise
    except gw.Error as error:
        # The next run takes it before it does anything else
        gw.warn(f"The reward of the quest is left for the next run: {error}")
