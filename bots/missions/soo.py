"""Clears the three floors of Shards of Orr, lights the braziers, kills Fendi Nin and opens the chest at the end.

Ported from src/missions/SoO.au3 of BotsHub, by TDawg, with Gahais, Copyright 2025 caustic-kronos, Apache License 2.0.
Changed: written in Python for Rust4GW.
"""

import dungeon as shared
import gw
from dungeon import LEAVE, PlayerDied, fight_along, fight_to, find_key, is_down, is_near, use
from gw import EARSHOT, SPELLCAST

BAY = "ARBOR_BAY"
FLOOR_1 = "SHARDS_OF_ORR_LVL_1"
FLOOR_2 = "SHARDS_OF_ORR_LVL_2"
FLOOR_3 = "SHARDS_OF_ORR_LVL_3"
STEPS = 12

QUEST = "LOST_SOULS"
QUEST_NAME = "Lost Souls"
QUEST_NPC = (12056, -17882)
IN_FRONT_OF_NPC = (11996, -17846)
# If the quest cannot be taken, the original tries this answer too
OTHER_ANSWER = 0x832405

# The JSON file has the range for all but the second floor and the boss
FOES_NEAR = SPELLCAST + 100
BOSS_RANGE = SPELLCAST + 500
SHRINE_RANGE = 2000

ENTRANCE = (11156, -17802)
SHRINE_1 = (-11657, 10465)
SHRINE_2 = (-14076, -19457)
SHRINE_3 = (17544, 18810)
KEY_BOSS_1 = (6300, 10400)
KEY_BOSS_3 = (-10000, 3000)
DOOR_1 = (15041, 5475)
DOOR_2 = (-18725, -9171)
DOOR_3 = (-9214, 6323)
CHEST = (-15800, 16950)

TORCH = 22342
# A torch or brazier is used so often, as a lost command would spoil the whole room
PRESSES = 3

# With this death penalty the run is given up
WORST_MORALE = -60
# From here on a Powerstone of Courage is worth it
DEEP_MORALE = -44
BOSS_POWERSTONES = 2
POWERSTONE_PAUSE = 5

WAY_LIMIT = 15 * 60
FLOOR_1_LIMIT = 20 * 60
# The first one, and four after it
FLOOR_1_TRIES = 5
FLOOR_3_LIMIT = 25 * 60
BOSS_TRIES = 12


def run(gw):
    # Consets are only used up inside the dungeon, and the stone only on the second floor and at the boss
    save("conset", "summoning_stone")
    go_to_dungeon()
    gw.step(3, STEPS, "Taking the quest")
    renew_quest()
    save("summoning_stone")
    clear_floor_1()
    save()
    clear_floor_2()
    save("summoning_stone")
    clear_floor_3()
    kill_boss()
    save("conset", "summoning_stone")
    gw.step(12, STEPS, "Opening the chest")
    open_chest()
    shared.finish(BAY, take_reward)


def save(*names):
    gw.items.save_consumables(names)


def go(*points):
    """Without fighting, and on to the next point if something is in the way."""
    for point in points:
        gw.move.run_to(point)


# Torches


class Torch:
    """The torch that the player carries in both hands. It falls down when the player dies."""

    def __init__(self):
        self.is_carried = False

    def pick_up(self):
        """If one lies in sight."""
        for torch in gw.items.on_ground(TORCH)[:1]:
            gw.info("Picking up the torch")
            self.is_carried = gw.items.pick_up(torch)
            if not self.is_carried:
                gw.agents.check_alive()
                gw.warn("The torch could not be picked up")

    def take_from_chest(self, chest):
        gw.info("Opening the chest with the torch")
        # Twice, to be sure
        for _ in range(2):
            go(chest)
            gw.sleep_about(0.5)
            use(chest, "The chest with the torch", times=2)
        for _ in range(2):
            gw.items.pick_up_items(leave=LEAVE)
            gw.sleep_about(1)
        self.pick_up()

    def fall(self):
        self.is_carried = False

    def check(self):
        if not self.is_carried:
            raise gw.Error("there is no torch, so the braziers cannot be lit")

    def light(self, fire, braziers):
        """Lights the torch at a fire, and the braziers with it."""
        self.check()
        gw.info("Lighting the torch")
        self.hold_to(fire, "The fire for the torch")
        self.light_braziers(braziers)

    def light_braziers(self, braziers, first=1):
        for number, brazier in enumerate(braziers, first):
            gw.info(f"Lighting brazier {number}")
            self.hold_to(brazier, f"Brazier {number}")

    def hold_to(self, fire, what):
        # Someone who dies on the way there lives again before `use` ends, but without the torch
        before = gw.party.morale()
        use(fire, what, PRESSES)
        if gw.party.morale() < before:
            raise PlayerDied("the player died with the torch")

    def drop(self):
        gw.info("Putting down the torch")
        try:
            gw.items.drop_bundle()
        except gw.CommandLost as error:
            gw.warn(f"The torch: {error}")
        self.is_carried = False
        gw.sleep_about(0.5)


torch = Torch()


# The death penalty


class Powerstones:
    """Uses Powerstones of Courage: one for each floor, and two at the boss."""

    def __init__(self):
        self.is_at_boss = False
        self.floor_has_had_one = False
        self.used_at_boss = 0
        # A third one would be needed at the boss
        self.is_lost = False
        self.next_look = 0
        self.has_warned = False

    def enter_floor(self):
        self.floor_has_had_one = False

    def keep_up(self):
        if self.is_lost or gw.now() < self.next_look or is_down():
            return
        self.next_look = gw.now() + 1
        if self.floor_has_had_one and not self.is_at_boss:
            return
        morale = [gw.party.morale()] + [gw.party.morale(hero.number) for hero in gw.party.heroes()]
        if min(morale) > DEEP_MORALE:
            return
        if self.used_at_boss >= BOSS_POWERSTONES:
            self.is_lost = True
        elif gw.items.use_powerstone():
            gw.info("Used a Powerstone of Courage against the death penalty")
            self.next_look = gw.now() + POWERSTONE_PAUSE
            if self.is_at_boss:
                self.used_at_boss += 1
            else:
                self.floor_has_had_one = True
        else:
            self.next_look = gw.now() + POWERSTONE_PAUSE
            if not self.has_warned:
                gw.warn("The death penalty is deep, but no Powerstone of Courage could be used")
            self.has_warned = True


powerstones = Powerstones()


def before_try():
    if powerstones.is_lost:
        raise gw.Error("the death penalty is deep again, and both Powerstones of Courage for the boss are used")
    if gw.party.morale() <= WORST_MORALE:
        raise gw.Error("the party was wiped too often: the player has a death penalty of 60 %")
    gw.party.call_all_back()
    gw.items.raise_morale()
    powerstones.keep_up()


dungeon = shared.Dungeon(before_try, after_death=torch.fall)


# To the dungeon


def go_to_dungeon():
    gw.step(1, STEPS, "Leaving for Arbor Bay")
    gw.travel.leave_outpost([(16448, 14830), (15827, 13368), (15450, 12680)], BAY)
    gw.step(2, STEPS, "Way to Shards of Orr")
    shared.take_blessing((16362, 11627), near=(16327, 11607))
    way = [(13122, 10437), (10668, 6530), (11891, -224), (8803, -5104), (8125, -8247), (8634, -11529)]
    way += [(9559, -13494), (10314, -16111), ENTRANCE]

    def walk():
        # Points that lie behind the player are left out
        away = gw.agents.player().distance_to(ENTRANCE)
        ahead = [point for point in way[:-1] if gw.Position(*point).distance_to(ENTRANCE) < away]
        fight_along(ahead + [ENTRANCE])

    dungeon.clear(BAY, way, walk, limit=WAY_LIMIT)


def renew_quest():
    """Takes the reward of the last run, renews the quest by going into the dungeon and out again, and takes it anew."""
    take_reward()
    enter_dungeon()
    gw.info("Leaving the dungeon again, so that the quest can be taken anew")
    gw.move.move_to((-15000, 8600))
    gw.travel.exit_to((-15650, 8900), BAY)
    gw.move.follow([(10218, -18864), (11177, -17683), IN_FRONT_OF_NPC])
    if gw.quests.is_in_log(QUEST):
        gw.info("The quest is in the log already")
    else:
        take_quest()
    enter_dungeon()


def take_reward():
    shared.take_reward(QUEST, QUEST_NAME, QUEST_NPC, IN_FRONT_OF_NPC)


def take_quest():
    def ask(answer):
        what = f"take the quest {QUEST_NAME}"
        shared.ask_for(QUEST_NPC, what, answer, lambda: gw.quests.is_in_log(QUEST))

    try:
        ask(lambda: gw.quests.take(QUEST))
    except gw.Interrupted:
        raise
    except gw.Error as error:
        gw.warn(f"{error}, trying another answer")
        ask(lambda: gw.npc.answer([OTHER_ANSWER]))


def enter_dungeon():
    gw.move.follow([(11177, -17683), (10218, -18864), (9519, -19968)])
    gw.travel.exit_to((9250, -20200), FLOOR_1)


def take_blessing(at):
    """From the shrine near a point, if it is in sight. It is gone after the first visit, so another NPC must not be taken."""

    def shrines():
        npcs = [agent for agent in gw.agents.all() if agent.allegiance == "npc" and not agent.is_dead]
        return sorted((npc for npc in npcs if npc.distance_to(at) <= SHRINE_RANGE), key=lambda npc: npc.distance_to(at))

    if not is_near(at, gw.COMPASS):
        return False
    try:
        # The map may have loaded only now
        gw.wait_until("the shrine", 3, shrines)
    except gw.Timeout:
        gw.info("There is no shrine for a blessing here")
        return False
    return shared.take_blessing(shrines()[0])


def pass_exit(door, what, at, floor):
    try:
        gw.travel.exit_to(at, floor)
    except gw.Error as error:
        if isinstance(error, gw.Interrupted) or is_down():
            raise
        raise gw.Error(f"{error}. Perhaps {door} did not open{what}") from None


# The first floor


def clear_floor_1():
    powerstones.enter_floor()
    gw.step(4, STEPS, "First floor: way to the second beacon")
    is_blessed = False

    def to_second_beacon():
        nonlocal is_blessed
        if is_blessed:
            go(SHRINE_1)
        else:
            is_blessed = take_blessing(SHRINE_1)
        go((-11750, 9925))
        fight_along([(-10486, 9587), (-6196, 10260), (-4000, 12000), (-2200, 13000), (2650, 16200)])
        fight_along([(3350, 15400), (4200, 14325), (7600, 12500), (9200, 12000)])

    dungeon.clear(FLOOR_1, [(9232, 11483)], to_second_beacon, limit=FLOOR_1_LIMIT, most=FLOOR_1_TRIES)

    gw.step(5, STEPS, "First floor: key and third beacon")
    has_key = True

    def to_third_beacon():
        nonlocal has_key
        fight_along([(7300, 12200), KEY_BOSS_1])
        gw.items.pick_up_items(leave=LEAVE)
        has_key = find_key(KEY_BOSS_1)
        fight_to((11200, 13900))
        # Past the poison trap, while the heroes wait
        gw.party.spread_heroes()
        go((12500, 14250), (11200, 13900))
        gw.sleep_about(1)
        gw.party.call_all_back()
        gw.sleep_about(1)
        fight_along([(12500, 14250), (13750, 15900), (16000, 17000), (16000, 12000)])

    dungeon.clear(FLOOR_1, [(16134, 11781)], to_third_beacon)
    gw.step(6, STEPS, "First floor: door")
    dungeon.clear(FLOOR_1, [(14750, 5250)], lambda: fight_along([(14000, 7400), (14400, 6000), (15000, 5300)]))

    def through_door():
        gw.info("Opening the door")
        for _ in range(2):
            go(DOOR_1)
            gw.sleep_about(0.5)
            use(DOOR_1, "The door", times=2, log=gw.info)
        what = "" if has_key else ", as the key of its boss was not found"
        try:
            fight_along([(18000, 1900), (19700, 700)], flag_heroes=True)
        except gw.Error as error:
            if isinstance(error, (gw.PartyWiped, gw.Interrupted)) or is_down():
                raise
            raise gw.Error(f"{error}. Perhaps the door did not open{what}") from None
        go((20000, 900))
        pass_exit("the door", what, (20400, 1300), FLOOR_2)

    problem = "the party does not get to the second floor"
    dungeon.repeat(FLOOR_1, problem, lambda: gw.map.is_on(FLOOR_2), through_door)


# The second floor


def sweep(*points):
    fight_along(points, range=FOES_NEAR, approach_first=False)


def sweep_if_foes(at):
    """Foes that are near have to be dead before the player uses something."""
    if gw.agents.foes_in_range(FOES_NEAR) > 0:
        gw.info("There are foes, killing them first")
        sweep(at)


def carry_along(*points):
    """Picks up the torch again after each point, in case the player has died on the way."""
    for point in points:
        sweep(point)
        torch.pick_up()


def clear_floor_2():
    powerstones.enter_floor()
    gw.step(7, STEPS, "Second floor: first torch room")
    room = FirstRoom()
    problem = "the party does not get through the first torch room"
    dungeon.repeat(FLOOR_2, problem, lambda: is_near(FirstRoom.END, EARSHOT), room.walk)
    gw.step(8, STEPS, "Second floor: second torch room and door")
    room = SecondRoom()
    problem = "the party does not get to the third floor"
    dungeon.repeat(FLOOR_2, problem, lambda: gw.map.is_on(FLOOR_3), room.walk)


class FirstRoom:
    CHEST = (-14709, -16548)
    ENTRY = (-10033, -12701)
    # Where the torch is put down
    LAST_BRAZIER = (-8912, -13586)
    END = (-11000, -6000)
    WAY_OUT = [(-10500, -9600), (-11000, -7800), END]

    def __init__(self):
        self.is_lit = False
        self.is_begun = False

    def walk(self):
        take_blessing(SHRINE_2)
        if self.is_lit:
            sweep((-14600, -16650), (-16600, -16500), (-9300, -17300), (-9600, -16600), self.ENTRY, (-9358, -12411))
            self.leave()
            return
        if self.is_begun and not is_near(SHRINE_2):
            # Only the player had died. The original goes on from there without the torch
            gw.move.go_to(SHRINE_2)
        self.is_begun = True

        sweep((-14600, -16650), (-16600, -16500))
        sweep_if_foes(self.CHEST)
        torch.take_from_chest(self.CHEST)
        carry_along((-9300, -17300), (-9600, -16600))
        if not torch.is_carried:
            # It may lie in the room, where the player has died. The original does not look there and goes on without it
            carry_along(self.ENTRY)
        torch.light((-11242, -14612), [])
        go(self.ENTRY)
        sweep_if_foes(self.ENTRY)
        torch.light_braziers([(-11019, -11550), (-9028, -9021), (-6805, -11511), (-8984, -13842)])
        self.is_lit = True
        torch.drop()
        sweep((-9358, -12411), (-10143, -11136), (-8871, -9951), (-7722, -11522))
        self.leave()

    def leave(self):
        """Takes the torch along for the second room."""
        go(self.LAST_BRAZIER)
        gw.sleep_about(0.5)
        torch.pick_up()
        carry_along(*self.WAY_OUT)
        go(self.END)


class SecondRoom:
    FIRE = (-3717, -4254)

    def __init__(self):
        self.is_lit = False
        self.was_at_door = False

    def walk(self):
        if is_near(SHRINE_2):
            gw.info("Fighting back from the shrine")
            sweep((-9600, -16600), FirstRoom.ENTRY, (-10500, -9600), FirstRoom.END)
            torch.pick_up()
        elif self.was_at_door:
            self.go_back()

        # There is a poison trap between the first two
        carry_along((-6900, -4200), (-5000, -3500), (-4000, -4000), (-3900, -4163))
        sweep_if_foes(self.FIRE)
        if torch.is_carried or not self.is_lit:
            torch.light(self.FIRE, [(-8251, -3240), (-8278, -1670)])
            self.is_lit = True
            torch.drop()
        sweep((-6553, -2347), (-7733, -2487), (-6481, -2668))
        gw.items.pick_up_items(leave=LEAVE)
        sweep((-9000, -4350), (-11204, -4331), (-11500, -8400), (-16000, -8700), (-17500, -9500))
        self.was_at_door = True

        sweep_if_foes(DOOR_2)
        gw.info("Opening the door")
        # Several times, to be sure
        for _ in range(3):
            go(DOOR_2)
            use(DOOR_2, "The door", times=2, log=gw.info)
        go(DOOR_2)
        pass_exit("the door", ", as the braziers are probably still dark", (-19300, -8200), FLOOR_3)

    def go_back(self):
        """From the door, with the torch that lies on the way."""
        sweep((-17500, -9500))
        torch.pick_up()
        go((-16000, -8700), (-11500, -8400), (-11204, -4331), (-10500, -9600), FirstRoom.LAST_BRAZIER)
        torch.pick_up()
        go((-10500, -9600), FirstRoom.END)
        torch.pick_up()


# The third floor


def clear_floor_3():
    powerstones.enter_floor()
    # Nothing is carried from one map to the next
    torch.fall()
    gw.step(9, STEPS, "Third floor: way to the braziers")

    def to_braziers():
        take_blessing(SHRINE_3)
        fight_along([(16337, 16366), (16313, 17997)], flag_heroes=True)
        fight_along([(16000, 18400), (10000, 19425), (9600, 18700), (9100, 18000)])
        fight_along([(9000, 17000), (8000, 15000)], flag_heroes=True)
        fight_along([(4000, 9200), (1800, 7500), (2300, 8000), (1100, 7100)])

    dungeon.clear(FLOOR_3, [(1100, 7100)], to_braziers)
    gw.step(10, STEPS, "Third floor: braziers and key")
    room = LastBraziers()
    problem = "the party does not get to the boss room"
    is_there = lambda: is_near((-8650, 9200))
    dungeon.repeat(FLOOR_3, problem, is_there, room.walk, reason="perhaps the door did not open", limit=FLOOR_3_LIMIT)


class LastBraziers:
    CHEST = (16134, 17590)

    def __init__(self):
        self.is_done = False
        self.has_key = True

    def walk(self):
        if self.is_done:
            self.go_to_portal()
            return
        fight_along([(-2300, 8000), (-4500, 6500), (-6523, 5533), (-10000, 3400), (-11500, 3500)])
        gw.info("All the way back for the torch")
        for point in [(-4723, 6703), (-1337, 7825), (2913, 8190), (5846, 11037), (9796, 18960), (14068, 19549)]:
            fight_to(point)
            # From an earlier try. The original leaves it there, and has none then
            torch.pick_up()
        gw.agents.check_alive()
        torch.take_from_chest(self.CHEST)
        gw.agents.check_alive()

        torch.light((15692, 17111), [(12969, 19842)])
        go((9657, 18783))
        torch.light_braziers([(8236, 16950)], 2)
        go((8000, 14708), (6102, 12590))
        torch.light_braziers([(5549, 9920), (-536, 6109)], 3)
        go((-2346, 7961), (-4329, 6606))
        torch.light_braziers([(-3814, 5599), (-4959, 7558), (-7532, 4536), (-8814, 3727), (-11044, 482), (-12686, 2945)], 5)
        torch.drop()
        gw.agents.check_alive()

        gw.info("Killing the boss with the key")
        fight_along([(-11600, 2400), KEY_BOSS_3])
        gw.items.pick_up_items(leave=LEAVE)
        self.has_key = find_key(KEY_BOSS_3)
        fight_to((-9200, 6000))
        gw.info("Opening the door")
        for _ in range(2):
            gw.sleep_about(0.5)
            go(DOOR_3)
            use(DOOR_3, "The door", times=2, log=gw.info)
        self.is_done = True
        self.go_to_portal()

    def go_to_portal(self):
        try:
            fight_along([(-9850, 7600), (-8650, 9200)])
        except gw.Error as error:
            if isinstance(error, (gw.PartyWiped, gw.Interrupted)) or is_down():
                raise
            what = "" if self.has_key else ", as the key of its boss was not found"
            raise gw.Error(f"{error}. Perhaps the door to the boss did not open{what}") from None


# The boss


def kill_boss():
    gw.step(11, STEPS, "Third floor: Fendi Nin")
    powerstones.is_at_boss = True
    is_first = True

    def fight(points, **options):
        fight_along(points, range=BOSS_RANGE, until=keep_up, **options)

    def through_boss_room():
        nonlocal is_first
        if not is_first:
            fight([(-9850, 7600)])
        is_first = False
        fight([(-8650, 9200), (-9150, 10250), (-9450, 10550), (-13300, 13550)])
        go((-13900, 13500))
        # There are fire traps from here on
        fight([(-15250, 15900)], flag_heroes=True)
        save()
        fight([(-16300, 16600), (-15850, 17500)], flag_heroes=True)
        gw.sleep(1)

    problem = f"the quest {QUEST_NAME} is not done"
    is_dead = lambda: gw.quests.has_reward(QUEST)
    dungeon.repeat(FLOOR_3, problem, is_dead, through_boss_room, reason="Fendi Nin was not killed", tries=BOSS_TRIES)


def keep_up():
    """Calls another ally and helps the party as soon as that is needed. Never ends the fight."""
    if not gw.quests.has_reward(QUEST):
        gw.items.use_consumables()
        powerstones.keep_up()
    return False


def open_chest():
    gw.party.call_all_back()
    go(CHEST)
    use(CHEST, "The chest at the end", times=2)
    # What falls out takes a moment to come
    gw.sleep_about(3)
    for _ in range(4):
        gw.items.pick_up_items(leave=LEAVE)
        gw.sleep_about(1)
