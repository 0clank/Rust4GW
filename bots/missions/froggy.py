"""Clears both floors of Bogroot Growths, kills the boss and opens the chest at the end.

Ported from src/missions/Froggy.au3 of BotsHub, by TDawg, with Gahais, Copyright 2025 caustic-kronos, Apache License 2.0.
Changed: written in Python for Rust4GW.
"""

import dungeon as shared
import gw
from dungeon import LEAVE, ask_for, fight_along, fight_to, find_key, is_down, take_blessing
from gw import SPELLCAST

SWAMP = "SPARKFLY_SWAMP"
FLOOR_1 = "BOGROOT_GROWTHS_LVL_1"
FLOOR_2 = "BOGROOT_GROWTHS_LVL_2"
STEPS = 10

# The original has another quest as a choice, Tekk's War: "TEKKS_WAR" from the NPC at (12500, 22648), with 0x833905
QUEST = "GIRIFFS_WAR"
QUEST_NPC = (12308, 22836)
FIRST_STEP = 0x832205
IN_FRONT_OF_NPC = (12061, 22485)

BOSS_RANGE = SPELLCAST + 300
KEY_BOSS = (16841, -5619)
DOOR = (17888, -6243)
CHEST = (15086, -19132)

# With so many of the party at the worst death penalty after a wipe, the run is given up
WORST_MORALE = -60
MOST_WEAK = 4
BOSS_TRIES = 12
BOSS_TIME = 4 * 60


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
    shared.finish(SWAMP, take_reward)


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
        ask_for(QUEST_NPC, "take the quest Giriff's War", lambda: gw.quests.take(QUEST), lambda: gw.quests.is_in_log(QUEST))
    # Its first step is to talk to him once more
    for _ in range(2):
        gw.npc.talk(QUEST_NPC, dialogs=[FIRST_STEP])
    enter_dungeon()


def take_reward():
    shared.take_reward(QUEST, "Giriff's War", QUEST_NPC, IN_FRONT_OF_NPC)


def enter_dungeon():
    gw.move.follow([(12228, 22677), (12470, 25036), (12968, 26219)])
    gw.travel.exit_to((13097, 26393), FLOOR_1)


def check_party():
    morale = [gw.party.morale()] + [gw.party.morale(hero.number) for hero in gw.party.heroes()]
    weak = sum(one <= WORST_MORALE for one in morale)
    if weak >= MOST_WEAK:
        raise gw.Error(f"the party was wiped too often: {weak} have a death penalty of 60 %")


dungeon = shared.Dungeon(gw.items.raise_morale, check_party)
clear = dungeon.clear


# The first floor


def clear_floor_1():
    gw.step(4, STEPS, "First floor: nettles cave")

    def to_cave_exit():
        fight_along([(17619, 2687), (18168, 4788), (18880, 7749)])
        take_blessing((19058, 7952), near=(19063, 7875))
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
        take_blessing((-11055, -5533), near=(-11072, -5522))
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
        if self.had_key:
            return gw.items.pick_up_dungeon_keys()
        return find_key(KEY_BOSS)

    def open(self):
        gw.info("Opening the door")
        # Several times, to be sure
        for _ in range(3):
            gw.move.move_to(DOOR)
            for _ in range(2):
                gw.sleep_about(0.5)
                # Perhaps it is open already
                shared.use(DOOR, "The door", log=gw.info)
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
            if dungeon.recover(FLOOR_2, error):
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
        shared.use(CHEST, "The chest at the end")
        gw.sleep_about(2.5)
        gw.items.pick_up_items(leave=LEAVE)
        gw.sleep_about(5)
