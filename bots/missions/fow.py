"""Clears the whole Fissure of Woe with its quests, and opens the chests.

Ported from src/missions/FoW.au3 of BotsHub, by TDawg, with Gahais, Copyright 2025 caustic-kronos, Apache License 2.0.
Changed: written in Python for Rust4GW.
"""

from datetime import datetime, timedelta, timezone

import gw
from gw import ADJACENT, COMPASS, EARSHOT, LONGBOW, NEARBY

FISSURE = "THE_FISSURE_OF_WOE"
STEPS = 11

# The way in. The Pantheon bonus week comes back every nine weeks, and this one began on a Monday
SCROLL = "FOW_SCROLL"
PANTHEON_WEEK = datetime(2026, 8, 3, 15, tzinfo=timezone.utc)
ROTATION = timedelta(weeks=9)
ENTRY_FEE = 1000
ENTER = [0x85, 0x86]
KNEEL_TRIES = 3
KNEEL_PAUSE = 3
# For each outpost: the way to the statue, another one if the first is blocked, and where Balthazar's champion appears
STATUES = {
    "CHANTRY_OF_SECRETS": ((-9900, 1000), [(-10400, 770), (-9900, 1000)], (-9900, 1000)),
    "TEMPLE_OF_THE_AGES": (
        (-2500, 18700),
        [(-4650, 18700), (-3600, 18700), (-3100, 18000), (-2400, 18750)],
        (-2400, 18750),
    ),
}

SHARD_WOLF = 2835
UNHOLY_TEXTS = 2619
HONEYCOMB = "HONEYCOMB"

TALK_LIMIT = 60
REVIVE_LIMIT = 120
# The original has no limit for these
DOOR_LIMIT = 15 * 60
FORGE_LIMIT = 10 * 60
PULL_LIMIT = 20 * 60
WOLF_LIMIT = 5 * 60
DEFENCE_LIMIT = 480

RASTIGAN = (-15750, -1700)
ARMY_NPC = (-7400, 11950)
FORGE_NPC = (-7450, 11700)
TEMPLE_NPC = (1850, -200)
SLAVES_NPC = (12050, 6500)


def run(gw):
    play(enter_at_statue)


def play(enter):
    # The original looks for them at the beginning of a part, not in the middle of it
    gw.items.save_consumables(["summoning_stone"])
    gw.step(1, STEPS, "Entering the Fissure of Woe")
    enter()
    eat_honeycombs()
    tower_of_courage()
    great_battlefield()
    temple_of_war()
    spider_cave_and_shore()
    lake_of_fire()
    tower_of_strength()
    burning_forest()
    forest_of_the_wailing_lord()
    griffons()
    temple_loot()


# The way in


def is_pantheon_week(now):
    return (now - PANTHEON_WEEK) % ROTATION < timedelta(weeks=1)


def enter_with_scroll():
    gw.info("Using a scroll to enter the Fissure of Woe")
    try:
        if not gw.items.use_item(SCROLL):
            raise gw.Refused("there is no Passage Scroll to the Fissure of Woe in the bags or in the storage chest")
    except gw.CommandLost as error:
        # Perhaps it was only slow. Another try could cost another scroll
        gw.warn(f"{error}")
    try:
        gw.map.wait_for_map(FISSURE)
    except gw.Timeout:
        raise gw.Refused("the scroll did not lead into the Fissure of Woe. Look whether it is used up") from None


def enter_at_statue():
    if not is_pantheon_week(datetime.now(timezone.utc)):
        raise gw.Refused(
            "this is no Pantheon bonus week, so entering would cost 1 platinum. Nothing was spent. "
            "The variant with a scroll works in every week"
        )
    way, other_way, champion = next(places for outpost, places in STATUES.items() if gw.map.is_on(outpost))
    gw.info("Going to the statue of Balthazar")
    try:
        gw.move.move_to(way)
    except gw.Interrupted:
        raise
    except gw.Error as error:
        gw.info(f"{error}. Trying another way")
    if gw.agents.player().distance_to(way) > ADJACENT:
        gw.move.follow(other_way)
    wait_for_champion(champion)
    gold = gw.items.gold()
    gw.npc.talk(champion, dialogs=ENTER)
    try:
        gw.map.wait_for_map(FISSURE)
    except gw.Timeout:
        raise gw.Error("could not enter the Fissure of Woe. Perhaps this is no Pantheon bonus week") from None
    if gold - gw.items.gold() >= ENTRY_FEE:
        raise gw.Refused("entering has cost 1 platinum, so this is no Pantheon bonus week. No more gold is spent")


def wait_for_champion(at):
    def is_there():
        return any(one.allegiance == "npc" and one.distance_to(at) <= ADJACENT for one in gw.agents.all())

    if is_there():
        return
    # The original kneels once. The command can be lost
    for _ in range(KNEEL_TRIES):
        gw.npc.kneel()
        try:
            gw.wait_until("the champion of Balthazar", KNEEL_PAUSE, is_there)
            return
        except gw.Timeout:
            pass
    raise gw.Refused("the champion of Balthazar did not appear. Nothing was spent")


# Consumables


def eat_honeycombs():
    """Two of them, for 10 % morale."""
    before = gw.items.count_carried(HONEYCOMB)
    gw.items.use_consumables()
    # The first one is only gone if the user permits it
    if gw.items.count_carried(HONEYCOMB) < before:
        try:
            gw.items.use_item(HONEYCOMB)
        except gw.CommandLost as error:
            gw.warn(f"{error}")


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
    if not gw.map.is_on(FISSURE):
        raise gw.Error("the party is no longer in the Fissure of Woe")
    if gw.party.is_party_wiped():
        raise gw.PartyWiped("the party was wiped, and the Fissure of Woe has no shrine to come back from")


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


def fight_here():
    try:
        gw.fight.kill_foes()
        survive()
    except gw.Error as error:
        go_on_after(error)


def kill_shard_wolf():
    until = gw.now() + WOLF_LIMIT
    while wolves := [foe for foe in gw.agents.foes(COMPASS) if foe.model == SHARD_WOLF]:
        if gw.now() > until:
            gw.warn("A shard wolf is in sight, but the party does not get to it. Going on")
            return
        fight_to(wolves[0], range=COMPASS)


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
    if gw.quests.is_in_log(quest):
        gw.info(f"The quest {name_of(quest)} is in the log already")
        return
    ask_about(npc, ask)
    talk_until(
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


# The parts


def tower_of_courage():
    gw.step(2, STEPS, "Tower of Courage")
    call_ally()
    gw.info("Clearing the west of the tower")
    fight_along([(-21000, 1500), (-19500, 1000), (-21000, 1500), (-22000, -2000), (-22000, -6000), (-20000, -6000)])
    fight_along([(-19000, -4000), (-17000, -5000)])
    gw.info("Rastigan should start moving")
    fight_along([(-17000, -2500), (-14000, -3000)])
    gw.info("Clearing the east of the tower")
    fight_along([(-14000, -1000), (-15000, 0), (-14600, -2600)])
    wait_for_door((-15000, -2000))
    fight_to((-15500, -2000))

    move_along([(-15700, -1700)])
    take_quest("TOWER_OF_COURAGE", RASTIGAN)
    take_reward("TOWER_OF_COURAGE", RASTIGAN)
    take_quest("THE_WAILING_LORD", RASTIGAN)
    check_party()


def wait_for_door(inside):
    gw.info("Waiting for the door to open")
    until = gw.now() + DOOR_LIMIT
    tries = 0
    while gw.agents.player().distance_to(inside) > ADJACENT:
        if gw.now() > until:
            raise gw.Error("the door of the Tower of Courage did not open. Perhaps Rastigan is dead or stands still")
        if tries >= 20:
            gw.info("Rastigan does not move, going to him")
            fight_along([(-15500, -3500), (-17000, -3000), (-19000, -2100), (-17000, -3000), (-15500, -3500)])
            fight_to((-14600, -2600))
            tries = 0
        gw.move.start(inside)
        gw.sleep(3)
        tries += 1
        survive()


def great_battlefield():
    gw.step(3, STEPS, "The Great Battle Field")
    call_ally()
    spread = {"range": EARSHOT, "flag_heroes": True}
    fight_to((-9500, -6000))
    fight_along([(-6300, 1700), (-4700, 2900), (-5000, 10000), (-7000, 11400)], **spread)
    move_along([(-7326, 11892)])
    take_quest("ARMY_OF_DARKNESS", ARMY_NPC)

    gw.info("Getting the Unholy Texts")
    fight_along([(-1800, 14400), (1500, 16600)], **spread)
    fight_along([(2800, 15900), (2400, 14650)])
    pick_up_unholy_texts()
    move_along([(2100, 16500)])
    fight_along([(-3700, 13400), (-6700, 11200)], **spread)

    move_along([(-7350, 11875)])
    # The log does not show that this one is done
    ask_about(ARMY_NPC, 0x80CB07)
    if gw.quests.is_in_log("ARMY_OF_DARKNESS"):
        gw.warn("The quest Army Of Darkness is still in the log. Going on")
    take_quest("THE_ETERNAL_FORGEMASTER", FORGE_NPC)

    gw.info("Going to the forge")
    fight_along([(-4400, 10900), (700, 7600)], flag_heroes=True)
    gw.sleep(20)
    fight_along([(2800, 7900), (700, 7600)], flag_heroes=True)
    fight_to((1400, 6100))
    check_party()


def pick_up_unholy_texts():
    texts = gw.items.on_ground(UNHOLY_TEXTS)
    if not texts:
        if gw.items.count_carried(UNHOLY_TEXTS) == 0:
            gw.warn("The Unholy Texts are not on the ground. Going on without them")
        return
    for place in [(2300, 14700), (1800, 16500), (4400, 15800), (1900, 13800), None]:
        if gw.items.pick_up(texts[0], timeout=10):
            return
        survive()
        if place:
            gw.info("Could not get the Unholy Texts, trying from another place")
            move_along([place])
    gw.warn("Could not get the Unholy Texts. Going on without them")


def temple_of_war():
    gw.step(4, STEPS, "The Temple of War")
    call_ally()
    fight_along([(1800, 2100), (4300, 800), (4000, -1400), (2500, -2700), (1000, -2600), (-600, -1500), (-400, 800)])
    gw.info("Clearing the middle")
    move_along([(300, 1300)])
    fight_along([(1000, 500), (2000, 250), (2500, -300), (1850, -150)])

    def clear():
        fight_here()
        gw.sleep(1)

    work_on("THE_ETERNAL_FORGEMASTER", FORGE_LIMIT, clear)
    take_reward("THE_ETERNAL_FORGEMASTER", TEMPLE_NPC)
    take_quest("DEFEND_THE_TEMPLE_OF_WAR", TEMPLE_NPC)

    gw.info("Defending the Temple of War")
    quest = "DEFEND_THE_TEMPLE_OF_WAR"
    until = gw.now() + DEFENCE_LIMIT
    while gw.quests.is_in_log(quest) and not gw.quests.has_reward(quest) and gw.now() < until:
        hold(TEMPLE_NPC)

    npc = (1850, -150)
    take_reward("DEFEND_THE_TEMPLE_OF_WAR", npc)
    take_quest("RESTORE_THE_TEMPLE_OF_WAR", npc, ask=0x80CF03)
    take_quest("KHOBAY_THE_BETRAYER", npc, ask=0x80E003)
    take_quest("TOWER_OF_STRENGTH", (150, -1950))
    check_party()


def hold(point):
    """Fights and goes back to a point, for a moment."""
    fight_here()
    gw.move.start(point)
    gw.sleep(3)
    survive()


def spider_cave_and_shore():
    gw.step(5, STEPS, "Spider cave and Fissure Shore")
    call_ally()
    fight_along([(1800, -3700), (1800, -6900)])
    gw.info("Staying here for 30 seconds")
    for _ in range(10):
        hold((1800, -6900))
    fight_along([(2800, -9700), (1800, -12000), (1100, -13500)])
    take_quest("THE_HUNT", (3000, -14850))
    kill_shard_wolf()

    gw.info("Clearing the cave")
    fight_along([(1400, -11600), (-900, -9400), (-2500, -8500), (-4000, -9400), (-6100, -11400), (-7800, -13400)])
    fight_along([(-8400, -15800), (-8600, -17300), (-10000, -18500)])
    for point in [(-12900, -18000), (-13440, -15840), (-14800, -15600)]:
        fight_to(point)
        kill_shard_wolf()

    gw.info("Going back")
    fight_along([(-11800, -18400), (-8800, -18200), (-8500, -16200)])
    move_along([(-6700, -11750), (-1600, -8750), (1000, -11200)])
    check_party()


def lake_of_fire():
    gw.step(6, STEPS, "Lake of Fire")
    call_ally()
    fight_along([(4500, -9800), (7350, -11250), (9600, -8500), (15250, -9500)])
    fight_along([(20500, -8100), (20500, -12400), (18300, -14000)], range=EARSHOT)
    fight_to((19500, -15000), range=LONGBOW)
    check_party()


def tower_of_strength():
    gw.step(7, STEPS, "Tower of Strength")
    call_ally()
    move_along([(18300, -14000), (20500, -12400), (20500, -8100), (15250, -9500), (9600, -8500)])
    fight_to((11500, -4600))
    # The original does not spread the heroes here, although the names of its functions say so
    fight_along([(15000, -3100), (15800, -300)], range=EARSHOT)
    fight_along([(17600, 2200), (15000, 1000)])
    for point in [(13000, 500), (12000, 0)]:
        fight_to(point, range=EARSHOT)
        kill_shard_wolf()
    fight_to((15000, -1000))

    gw.info("Going back for the mage")
    fight_along([(10300, -5900), (6500, -11200), (1600, -7200)])
    gw.info("And back to the tower")
    fight_along([(6500, -12000), (10300, -5900), (15400, -1400)])
    # It opens when the mage has come
    inside = (16700, -1700)
    until = gw.now() + DOOR_LIMIT
    while gw.agents.player().distance_to(inside) > NEARBY:
        if gw.now() > until:
            raise gw.Error("the Tower of Strength did not open. Perhaps the mage is dead or has not come")
        move_along([inside])
        gw.sleep(1)


def burning_forest():
    gw.step(8, STEPS, "Burning Forest")
    call_ally()
    fight_along([(15200, -1100), (17400, 3300), (14100, 4000), (12100, 6750)])
    move_along([(12000, 6600)])
    take_quest("SLAVES_OF_MENZIES", SLAVES_NPC)

    gw.info("Clearing the Burning Forest")
    far = {"range": LONGBOW, "flag_heroes": True}
    near = {"range": EARSHOT, "flag_heroes": True}
    for _ in range(3):
        fight_along([(12600, 8000), (12000, 6600)], **far)
        gw.sleep_about(2.5)
    fight_along([(13090, 7580), (14800, 8500)], **far)
    fight_along([(16500, 9100), (19000, 8400), (20800, 8500)], **near)
    fight_along([(21700, 12600), (23000, 13100), (22880, 15000), (22200, 15800), (20900, 15900)], **near)
    fight_to((21240, 14530), **near)
    for point in [(21700, 12600), (19800, 11900), (18900, 12880), (17150, 12000)]:
        fight_to(point, **near)
        kill_shard_wolf()
    fight_along([(16200, 11000), (14800, 8500), (13000, 7700)], **near)
    move_along([(12000, 6600)])
    take_reward("SLAVES_OF_MENZIES", SLAVES_NPC)

    gw.info("Going to the Forest of the Wailing Lord")
    fight_to((9200, 12500))
    for point in [(1600, 12300), (-3250, 12160)]:
        fight_to(point)
        kill_shard_wolf()
    fight_along([(-5180, 8820), (-10750, 6300)], **near)
    check_party()


def forest_of_the_wailing_lord():
    gw.step(9, STEPS, "Forest of the Wailing Lord")
    gw.items.use_consumables()
    fight_to((-17500, 9750))
    fight_to((-20200, 9500), range=LONGBOW)
    fight_along([(-22000, 11000), (-20000, 13000)], range=EARSHOT)
    fight_to((-18000, 15000))
    fight_to((-18000, 14000), range=EARSHOT * 1.1)
    kill_shard_wolf()
    for point in [(-16300, 12000), (-15400, 11950)]:
        fight_to(point)
        kill_shard_wolf()
    fight_along([(-16160, 13325), (-16000, 13500)], range=EARSHOT)
    # These are the safer ways
    fight_along([(-20000, 13000), (-18000, 11000), (-20200, 14000)], range=EARSHOT)

    pull_wailing_lord()
    # What is left over
    fight_along([(-20200, 14000), (-21500, 15000)])
    gw.items.pick_up_items()

    gw.info("Opening the chest of the quest")
    chest = (-21500, 15400)
    move_along([chest])
    gw.party.flag_party((-17700, 10330))
    gw.sleep(20)
    use_chest(chest)
    gw.party.call_all_back()
    check_party()


def pull_wailing_lord():
    gw.info("Pulling the foes to the heroes")
    places = [(-20200, 13600), (-19900, 14000), (-20400, 13500), (-19900, 14250), (-20000, 13800), (-19750, 13800)]
    places.append((-19900, 13600))
    rounds = 0

    def pull():
        nonlocal rounds
        # In every round, as they are called back when the player dies
        for number, place in enumerate(places, start=1):
            gw.party.flag_hero(number, place)
        # The skeletons first, and then further in for the banshees
        to, pause = ((-21000, 14600), 17) if rounds < 2 else ((-21500, 15000), 12)
        rounds += 1
        move_along([to])
        gw.sleep(3)
        move_along([(-20500, 14200)])
        gw.sleep(pause)

    try:
        work_on("THE_WAILING_LORD", PULL_LIMIT, pull)
    finally:
        gw.party.call_all_back()


def griffons():
    gw.step(10, STEPS, "The griffons")
    # None of these from here on
    gw.items.save_consumables(["conset", "summoning_stone"])
    gw.info("Clearing the way for the griffons")
    to_tower = [(-17300, 9600), (-16500, 8500), (-7500, 5000), (-6750, -4250), (-9500, -6000), (-13750, -2750)]
    to_tower.append((-15750, -1750))
    fight_along([(-22000, 11000)] + to_tower)
    gw.sleep_about(5)
    gw.info("Killing the last shard wolf")
    look_for_wolf_at_tower()

    gw.info("Getting the griffons")
    fight_along([(-13750, -2750), (-9500, -6000), (-6750, -4250), (-7500, 5000), (-18250, 9500), (-20000, 9500)])
    move_along([(-21500, 15000)])
    take_quest("A_GIFT_OF_GRIFFONS", (-21600, 15050))
    fight_to((-22000, 11000))
    gw.sleep_about(1)
    gw.info("Leading the griffons back")
    fight_along(to_tower)
    gw.sleep_about(5)
    if not gw.quests.has_reward("THE_HUNT"):
        gw.info("The Hunt is not done, looking for a shard wolf")
        look_for_wolf_at_tower()
        gw.sleep_about(5)

    take_reward("THE_WAILING_LORD", RASTIGAN, ask=0x80CC06)
    take_reward("A_GIFT_OF_GRIFFONS", RASTIGAN)
    gw.info("Opening the chest of the quest")
    chest = (-15650, -1860)
    move_along([chest])
    gw.sleep(5)
    use_chest(chest)
    gw.party.call_all_back()
    check_party()


def look_for_wolf_at_tower():
    fight_to((-14430, -2750))
    for point in [(-18000, -3500), (-17600, -4800), (-16575, -5200)]:
        fight_to(point)
        kill_shard_wolf()
    fight_along([(-18000, -3500), (-13750, -2750), (-15750, -1750)])


def temple_loot():
    gw.step(11, STEPS, "Chests and rewards in the Temple of War")
    fight_along([(-9800, -4800), (-6800, -3800), (-8000, 5100)])
    if not gw.quests.has_reward("THE_HUNT"):
        gw.info("The Hunt is not done, looking for a shard wolf on the battlefield")
        for point in [(-5066, 11490), (-3455, 14190), (-1310, 14520), (-685, 10980)]:
            fight_to(point, range=2 * EARSHOT)
            kill_shard_wolf()
    fight_along([(1550, 5200), (1700, 2400)])
    gw.party.flag_party((1500, 7360))
    chest = (1585, -520)
    move_along([chest])
    gw.info("Opening the chest of the quest")
    use_chest(chest)
    gw.party.call_all_back()

    gw.info("Opening the chest of the mission")
    chest = (1800, 400)
    for _ in range(3):
        move_along([chest])
        gw.sleep_about(5)
        use_chest(chest)

    take_reward("RESTORE_THE_TEMPLE_OF_WAR", TEMPLE_NPC, ask=0x80CF06)
    take_reward("KHOBAY_THE_BETRAYER", TEMPLE_NPC, ask=0x80E006)
    take_reward("TOWER_OF_STRENGTH", (200, -1900))
    check_party()
