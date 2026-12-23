"""Clears the whole Underworld with the quests of the Reapers, and opens their chests.

Ported from src/missions/Underworld.au3 of BotsHub, by Akiro/The Great Gree, Gahais and BuddyLeeX, Copyright 2025
caustic-kronos, Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import COMPASS, EARSHOT, NEARBY, SPELLCAST, SPIRIT
from realm import (
    UNDERWORLD,
    call_ally,
    check_party,
    enter,
    fight_along,
    fight_here,
    fight_to,
    go_on_after,
    move_along,
    survive,
    take_quest,
    take_reward,
    use_chest,
    work_on,
)

STEPS = 10

KEEPER_OF_SOULS = 2373
VENGEFUL_AATXE = 2390

LOST_SOUL = (246, 7177)
MAYOR = (-12122, 968)
LABYRINTH_REAPER = (-5694, 12772)
VALE_REAPER = (-13211, 5322)
WASTES_REAPER = (526, 18407)
PLANES_REAPER = (11306, -17893)
POOLS_REAPER = (-6962, -19505)
PITS_REAPER = (8759, 6314)
SERPENTS_REAPER = (-8208, -5241)

# Back to the first questions of a Reaper
MENU = 0x7F
TO_LABYRINTH = [0x86, 0x8D]
TO_CHAOS_PLANES = [0x84, 0x8B]
TRAVEL_TRIES = 3

# The original has no limit for these. It says that the quests take 5 to 15 minutes
SPIRITS_LIMIT = 30 * 60
DEFENCE_LIMIT = 20 * 60
DRYDERS_LIMIT = 10 * 60
ESCORT_LIMIT = 20 * 60
GUESTS_LIMIT = 45 * 60
AATXE_LIMIT = 5 * 60
# Fights on one stretch of the way through traps
MOST_FIGHTS = 20

# The skills of the builds in the JSON file that need a certain place
SIGNET_OF_SPIRITS = 2
VAMPIRISM = 3
BLOODSONG = 4
PAIN = 5
ARMOR_OF_UNFEELING = 6
RECALL = 8
# GWA2_ID_Skills.au3
RECALL_ID = 925
SPIRIT_BUILD = {
    SIGNET_OF_SPIRITS: 1239,
    VAMPIRISM: 2110,
    BLOODSONG: 1253,
    PAIN: 1247,
    ARMOR_OF_UNFEELING: 1232,
    RECALL: RECALL_ID,
}
# Ending Recall disables all skills for 10 seconds
RECALL_LIMIT = 12
# The hero that the player comes to with Recall
RECALL_HERO = 5

# The way in front of the Four Horsemen: where to, which skill there, and how long to stay
KITE = [
    ((7468, -19050), None, 3),
    ((7468, -19050), None, 3),
    ((7468, -19050), VAMPIRISM, 0),
    ((7540, -19425), BLOODSONG, 0),
    ((7890, -19275), PAIN, 0),
    ((7770, -19742), SIGNET_OF_SPIRITS, 0),
    ((7770, -19742), ARMOR_OF_UNFEELING, 0),
    ((10480, -19800), None, 3),
    ((10480, -19800), None, 3),
    ((10480, -19800), None, 3),
    ((10480, -19800), VAMPIRISM, 0),
    ((10355, -19490), BLOODSONG, 0),
    ((10770, -19690), PAIN, 0),
    ((10660, -19330), SIGNET_OF_SPIRITS, 0),
    ((10660, -19330), ARMOR_OF_UNFEELING, 0),
    ((11306, -17893), None, 4),
    ((11306, -17893), None, 4),
]
# With less health the player gives up kiting
KITE_HEALTH = 0.3
# The heroes hold the place at the Reaper for so long, and then the party looks for those that are left
STAND_FOR = 4 * 60


def run(gw):
    play()


def play(with_scroll=False):
    # The original looks for them at the beginning of a part, not in the middle of it
    gw.items.save_consumables(["summoning_stone"])
    gw.step(1, STEPS, "Entering the Underworld")
    enter(UNDERWORLD, with_scroll)
    clear_chamber()
    clear_forgotten_vale()
    clear_frozen_wastes()
    clear_chaos_planes()
    clear_spawning_pools()
    clear_bone_pits()
    clear_twin_serpent_mountains()
    if not gw.quests.has_reward("RESTORING_GRENTH_S_MONUMENTS"):
        gw.warn("Restoring Grenth's Monuments is not done, so the last two quests are left out")
        return
    take_reward("RESTORING_GRENTH_S_MONUMENTS", LABYRINTH_REAPER)
    escort_of_souls()
    unwanted_guests()


# Reapers and quests


def ask_reaper(reaper, area, dialogs):
    """Lets a Reaper take the party to another area. Nothing after it works from the wrong one."""
    gw.info(f"Asking the Reaper to take the party to {area}")
    reason = "nothing came of it"
    for _ in range(TRAVEL_TRIES):
        try:
            gw.npc.talk(reaper, dialogs=dialogs)
            gw.wait_until("the way with the Reaper", 5, lambda: gw.agents.player().distance_to(reaper) > SPIRIT)
            return
        except gw.Error as error:
            if isinstance(error, gw.Interrupted):
                raise
            reason = error
            survive()
        dialogs = [MENU] + [dialog for dialog in dialogs if dialog != MENU]
    raise gw.Error(f"the Reaper did not take the party to {area}. Perhaps it is dead: {reason}")


def to_labyrinth(reaper, *first):
    ask_reaper(reaper, "the Labyrinth", [*first, *TO_LABYRINTH])


def require_quest(quest, npc, ask=None):
    if not take_quest(quest, npc, ask=ask):
        raise gw.Error(f"the quest {quest.replace('_', ' ').title()} is not in the log, so the run cannot go on")


def post_heroes(places):
    for number, place in enumerate(places, start=1):
        gw.party.flag_hero(number, place)


def defend(quest, posts, at, pause, **options):
    """Kills the waves of foes that come until the quest is done. The heroes stay at their posts."""

    def kill_wave():
        has_died = fight_here(**options)
        gw.sleep_about(pause)
        # They were called back to revive the player
        if survive() or has_died:
            post_heroes(posts)
            move_along([at])

    work_on(quest, DEFENCE_LIMIT, kill_wave)


def loot_chest(way):
    """Goes to the chest of a quest and opens it. The heroes are far away, so that they get nothing."""
    move_along(way)
    gw.sleep(1)
    use_chest(way[-1])
    gw.party.call_all_back()


# Recall


def has_spirit_build():
    bar = gw.skills.skillbar()
    return all(bar[slot - 1].skill == skill for slot, skill in SPIRIT_BUILD.items())


def cast_recall(on):
    """Without it the player walks, so it is not needed."""
    try:
        if on is not None and gw.skills.use_when_recharged(RECALL, on, timeout=RECALL_LIMIT):
            return
        reason = "it was not used"
    except gw.Error as error:
        go_on_after(error)
        reason = error
    gw.warn(f"Recall did not work: {reason}. Going on")


def end_recall():
    """Brings the player back to whom Recall is on. False if it did not work."""
    # It is not known whether the game lists it with that one or with the player, so any will do
    try:
        target = next((target for skill, target in gw.skills.maintained() if skill == RECALL_ID), None)
        return target is not None and gw.skills.drop_enchantment(RECALL_ID, target)
    except gw.Error as error:
        go_on_after(error)
        return False


def npc_near(point):
    npcs = [one for one in gw.agents.all() if one.allegiance == "npc"]
    return min(npcs, key=lambda one: one.distance_to(point), default=None)


# Walking


def push_along(points):
    """Goes past foes that stand in the way, without fighting."""
    for point in points:
        try:
            if not gw.move.run_through(point, spread=100):
                gw.warn(f"Could not get to {point}. Going on")
            check_party()
        except gw.Error as error:
            go_on_after(error)


def sneak_along(points):
    """The whole party goes there without fighting."""
    for point in points:
        gw.party.flag_party(point)
        move_along([point])


def trigger_traps(heroes_at, way):
    """Walks over the traps alone, while the heroes wait."""
    gw.party.flag_party(heroes_at)
    move_along(way)
    gw.sleep_about(5)
    gw.party.call_all_back()


def fight_through_traps(points, loot=True):
    """As `fight_along`, but the heroes stand still while the player picks up items between the traps."""
    for point in points:
        if not loot:
            fight_to(point, range=SPELLCAST, loot=False)
            continue
        for _ in range(MOST_FIGHTS):
            has_fought = fight_once_towards(point)
            # In any case, as a short fight can go unnoticed
            loot_between_traps()
            if not has_fought:
                break


def fight_once_towards(point):
    """Ends after the first fight on the way. False if there was none."""
    has_fought = False

    def is_over():
        nonlocal has_fought
        is_fighting = gw.agents.foes_in_range(SPELLCAST) > 0
        has_fought = has_fought or is_fighting
        return has_fought and not is_fighting

    fight_to(point, range=SPELLCAST, loot=False, until=is_over)
    if has_fought:
        # What the last one drops takes a moment
        gw.sleep_about(0.5)
    return has_fought


def loot_between_traps():
    is_parked = False

    def park():
        nonlocal is_parked
        if not is_parked:
            gw.party.flag_party(gw.agents.player())
            is_parked = True

    try:
        gw.items.pick_up_items(SPELLCAST, while_walking=park)
        if is_parked:
            gw.sleep_about(5)
            gw.party.call_all_back()
        survive()
    except gw.Error as error:
        go_on_after(error)


# The areas


def clear_chamber():
    gw.step(2, STEPS, "The Chamber")
    call_ally()
    go_to_lost_soul()
    require_quest("CLEAR_THE_CHAMBER", LOST_SOUL)
    fight_along([(187, 6606), (-1977, 5802), (-1207, 6524), (-1361, 7832), (-805, 8886), (553, 9338)])
    # The Grasping Darkness comes up the stairs
    gw.sleep(30)
    fight_along([(-1495, 10562), (-2824, 10222), (-4210, 11372), (-4675, 11733), (-4186, 12722), (-4050, 13182)])
    fight_to((-5572, 13250))
    gw.info("Killing Terrorweb Dryders")
    fight_along([(-5694, 12772), (-5922, 11468), (-5897, 12496), (-5694, 12772)])
    check_party()
    take_reward("CLEAR_THE_CHAMBER", LABYRINTH_REAPER)
    require_quest("RESTORING_GRENTH_S_MONUMENTS", LABYRINTH_REAPER, ask=0x806D03)


def go_to_lost_soul(**options):
    """Clears the first half of the chamber. The bot Underworld Plains Trainer does so too, with options for the fights."""
    gw.info("Moving to left of the stairs")
    fight_along([(-495, 6509), (-2191, 5688)], **options)
    gw.info("Moving to the middle of the chamber")
    fight_along([(-1371, 7179), (-1244, 7835)], **options)
    gw.info("Killing Pop-Up")
    fight_to((-862, 8923), **options)
    gw.info("Going up Middle of chamber stairs")
    fight_to((-1669, 10631), **options)
    gw.info("Going for skeletons")
    fight_to((-2706, 10149), **options)
    gw.info("Killing skeletons")
    fight_along([(-1767, 10583), (-694, 8957)], **options)
    gw.info("Moving to Aatxes at top right of stairs")
    fight_along([(-106, 9116), (848, 9720)], **options)
    gw.info("Killing pop-up")
    fight_to((1204, 10380), **options)
    gw.info("Bottom Stairs right side chamber")
    fight_along([(1119, 12220), (1659, 12775), (2503, 13092), (3242, 12862), (2252, 13197), (1146, 12451)], **options)
    gw.info("Going back for quest")
    fight_along([(1196, 10567), (461, 9219), (879, 7759), (910, 7115)], **options)
    move_along([(378, 7209)])


def clear_forgotten_vale():
    gw.step(3, STEPS, "Forgotten Vale")
    call_ally()
    gw.info("Moving to Forgotten Vale")
    fight_along([(-5973, 12410), (-6330, 10177), (-5241, 8923), (-8641, 5709)])
    gw.info("Kill Popups")
    fight_to((-8009, 6331))
    gw.sleep_about(3)
    fight_to((-8641, 5709))
    fight_along([(-7264, 3390), (-7714, 2222), (-8694, 2213)], range=EARSHOT)
    gw.info("Kill Popups")
    fight_to((-7714, 2222), range=EARSHOT)
    gw.sleep_about(3)
    gw.info("Kill Grasping Darkness")
    fight_to((-9849, 1994), range=EARSHOT)
    fight_along([(-9025, 114), (-10838, -234), (-11684, 1200), (-15299, 566), (-14724, 2102), (-13845, 2391), (-13710, 3854)])
    gw.info("Kill Terrorweb Dryders")
    fight_to((-13491, 4605))
    gw.info("Kill Some Coldfire Patrols")
    fight_to((-13505, 6040), range=1.25 * EARSHOT, flag_heroes=True)
    gw.info("Waiting for Coldfire Patrols 1")
    gw.sleep_about(5)
    fight_to((-12745, 5980), range=1.25 * EARSHOT, flag_heroes=True)
    gw.info("Waiting for Coldfire Patrols 2")
    gw.sleep_about(5)
    fight_along([(-12533, 6296), (-13751, 7192), (-15065, 7074)], range=1.25 * EARSHOT, flag_heroes=True)
    gw.info("Waiting for Coldfire Patrols 3")
    gw.sleep_about(5)
    gw.info("Cleanup any Coldfires missed")
    fight_along([(-15975, 8443), (-12464, 7236), (-12521, 9882), (-11313, 9186)], range=1.25 * EARSHOT, flag_heroes=True)
    fight_along([(-10901, 11553), (-10825, 10397), (-9478, 9096), (-10799, 7361)], range=1.25 * EARSHOT, flag_heroes=True)
    gw.info("Go back to reaper")
    fight_along([(-12533, 6296), (-13230, 5246)])
    check_party()
    wrathful_spirits()


def wrathful_spirits():
    if not take_quest("WRATHFUL_SPIRITS", VALE_REAPER, ask=0x806E03):
        gw.party.call_all_back()
        return to_labyrinth(VALE_REAPER, MENU)

    def protect():
        gw.info("1st Group")
        move_along([(-13290, 3629), (-13200, 2657)])
        fight_to((-13881, 1866))
        gw.info("Protect Mayor Alegheri")
        move_along([(-13409, 1059)])
        fight_along([(-12908, 822), (-13194, 75), (-12908, 822), (-12250, 944)])
        gw.info("2nd Group")
        fight_along([(-11631, 839), (-10395, 286)])
        gw.info("3rd Group")
        fight_along([(-11631, 839), (-10972, 1709), (-10215, 1825)])
        gw.info("4th Group")
        fight_along([(-11631, 839), (-12250, 944), (-13296, 278)])
        gw.info("Moving to Final Group")
        fight_along([(-13229, 720), (-13849, 1291)])
        fight_along([(-13200, 2657), (-13290, 3629)], range=EARSHOT)
        fight_along([(-12530, 6322), (-13588, 7149), (-14825, 6855), (-15210, 5363)])
        gw.info("Final Group")
        fight_to((-15283, 3394))
        gw.info("Returning to reaper")
        fight_along([(-15210, 5363), (-14825, 6855), (-13588, 7149), (-12530, 6322), (-13665, 4673), (-13211, 5322)])

    work_on("WRATHFUL_SPIRITS", SPIRITS_LIMIT, protect)
    take_reward("WRATHFUL_SPIRITS", VALE_REAPER)
    gw.info("Parking Heroes out of loot range for chest.")
    gw.party.flag_party((-8233, 45))
    gw.sleep_about(30)
    loot_chest([(-13704, 4954)])
    fight_to((-13211, 5322))
    to_labyrinth(VALE_REAPER)
    check_party()


def clear_frozen_wastes():
    gw.step(4, STEPS, "Frozen Wastes")
    call_ally()
    gw.info("Moving to Frozen Wastes")
    fight_along([(-5129, 13248), (-4, 13337), (978, 12601), (1263, 10332), (1703, 10411), (2521, 10263), (3189, 9148)])
    fight_to((3255, 8279))
    gw.info("Killing aatxes and Grasping Darkness")
    fight_along([(3960, 7966), (5286, 7761), (5590, 8664), (5662, 9962), (6399, 10817), (7459, 11497), (8610, 12048)])
    fight_along([(8966, 12885), (8893, 13807), (8480, 14491), (7321, 15188)])
    gw.info("Killing Smite mob 1")
    fight_along([(7413, 16318), (8881, 17134), (9142, 16760)], range=EARSHOT)
    gw.info("Killing Smite mob 2")
    fight_along([(10193, 15872), (11159, 15195), (12473, 15153)], range=EARSHOT)
    gw.info("Killing Smite mob 3")
    fight_along([(13973, 17130), (13920, 19641), (12576, 20212), (11881, 20024)], range=EARSHOT, flag_heroes=True)
    gw.info("Killing Smite mob 4")
    fight_along([(11125, 20565), (9660, 21593), (8277, 22011)], range=EARSHOT)
    gw.info("Killing Smite mob 5")
    fight_along([(7785, 21633), (6229, 20807), (6034, 19970), (5635, 18749)], range=EARSHOT)
    gw.info("Killing Smite mob 6")
    fight_along([(5175, 17857), (4217, 16400)], range=EARSHOT)
    gw.info("Killing Smite mob 7")
    fight_along([(4121, 15928), (2643, 16990), (2754, 18508), (2827, 19050)], range=EARSHOT)
    gw.info("Killing Smite mob 8")
    fight_along([(2253, 19856), (784, 19901), (-498, 18792)], range=1.25 * EARSHOT)
    gw.info("Killing Smite mob 9")
    fight_along([(-837, 18762), (884, 20412), (418, 21487), (-1481, 20952)], range=EARSHOT)
    gw.info("Killing Smite mob 10")
    fight_along([(-2031, 20595), (-2568, 18775), (-4033, 18700), (-4701, 19366)], range=EARSHOT)
    fight_along([(-4033, 18700), (-2568, 18775), (-2031, 20595), (-1481, 20952), (418, 21487), (884, 20412), (12, 19396)])
    gw.info("Killing Dryders and moving to reaper")
    fight_along([(-458, 18492), (526, 18407)])
    check_party()
    servants_of_grenth()


def servants_of_grenth():
    gw.info("Setting heroes up for quest")
    posts = [(2158, 19713), (2482, 19482), (2756, 19080), (1854, 19723), (2080, 19392), (2303, 19144)]
    posts.append((2511, 18753))
    post_heroes(posts)
    gw.sleep_about(16)
    if not take_quest("SERVANTS_OF_GRENTH", WASTES_REAPER, ask=0x806603):
        gw.party.call_all_back()
        return to_labyrinth(WASTES_REAPER, MENU)
    gw.sleep_about(1)
    move_along([(1762, 20090)])
    gw.info("Killing waves of Dryders and Skeletons")
    defend("SERVANTS_OF_GRENTH", posts, (1762, 20090), 2.5, range=1.5 * EARSHOT, loot=False)
    fight_to((2514, 17133), range=1.5 * EARSHOT, loot=False)
    gw.party.call_all_back()
    fight_along([(3693, 16071), (4718, 16549), (6093, 19040)], range=1.5 * EARSHOT, loot=False)
    gw.info("Parking Heroes out of loot range for chest.")
    gw.party.flag_party((7656, 18838))
    move_along([(6093, 19040), (4718, 16549), (4514, 15732), (3828, 15754), (2514, 17133), (2799, 18863), (2762, 19787)])
    gw.items.pick_up_items(1.5 * EARSHOT)
    loot_chest([(2128, 19929), (800, 19825), (-326, 19043), (-293, 18508), (322, 18408), (646, 18064)])
    move_along([(560, 18377)])
    take_reward("SERVANTS_OF_GRENTH", WASTES_REAPER)
    to_labyrinth(WASTES_REAPER)
    check_party()


def clear_chaos_planes():
    gw.step(5, STEPS, "Chaos Planes")
    call_ally()
    gw.info("Moving to Chaos Plains")
    fight_along([(-4922, 13288), (-127, 13346), (1077, 12548), (1218, 10407), (2143, 10472), (3031, 10071), (3538, 7483)])
    fight_along([(4144, 5637), (3131, 5571), (2179, 4514), (1545, 4634), (217, 3801)])
    gw.info("Killing skeletons")
    fight_to((123, 3678))
    gw.info("Killing aatxes and grasping darkness")
    move_along([(-812, 1738)])
    fight_along([(-1168, 1754), (-2297, 1732), (-3432, 945), (-3063, 4219)])
    gw.info("Extra mobs on the ledge above forgotten vale")
    fight_along([(-3447, 4719), (-4559, 4954), (-5223, 4703), (-6031, 3642), (-6098, 2699), (-5639, 1794)], range=EARSHOT)
    fight_along([(-6147, 745), (-5639, 1794), (-6098, 2699), (-6031, 3642), (-5223, 4703), (-4559, 4954)], range=EARSHOT)
    fight_along([(-3447, 4719), (-3063, 4219), (-3432, 945), (-2711, -90), (-663, -535)], range=EARSHOT)
    gw.info("Moving to worms")
    fight_through_traps([(412, 1324)])
    gw.info("Clear Traps for Heroes")
    trigger_traps((412, 1324), [(1358, 2087)])
    fight_through_traps([(1835, 2562)])
    gw.info("Avoiding Worm 1")
    sneak_along([(2968, 2616), (3030, 2259), (2684, 1457)])
    gw.sleep_about(5)
    sneak_along([(3820, 1178)])
    gw.info("Avoiding Worm 2")
    sneak_along([(4608, 1467)])
    gw.info("Avoiding Worm 3")
    sneak_along([(5453, 602), (6290, 1341)])
    gw.party.call_all_back()
    gw.sleep_about(2.5)
    gw.info("Killing Charged Blackness")
    fight_through_traps([(6826, 1806), (7710, 1685)])
    gw.info("Killing Worm 4")
    fight_through_traps([(7905, 265)])
    gw.info("Clear Traps for Heroes")
    trigger_traps((7905, 265), [(8021, -275)])
    gw.sleep_about(2.5)
    gw.info("Avoiding Worm Mob 5 & 6")
    sneak_along([(8824, -1125), (8385, -2335), (8274, -4431)])
    gw.party.call_all_back()
    gw.info("Kill Charged Blackness")
    fight_through_traps([(8705, -4770), (8730, -5244), (8422, -6149)])
    gw.info("Kill Worm Mob 7")
    fight_through_traps([(7870, -7200)])
    gw.info("Kill Worm Mob 8")
    fight_through_traps([(7923, -7720)])
    gw.info("Clear Final Traps for Heroes")
    trigger_traps((7798, -7798), [(8873, -8096)])
    fight_along([(9747, -8488), (9621, -9465)])
    gw.sleep(5)
    gw.info("At planes")
    gw.info("Collecting Lords")
    fight_along([(9153, -10780), (10020, -11292), (10533, -10474)])
    gw.info("Killing Mindblade Mob 1")
    fight_to((10753, -11413))
    gw.info("Killing Mindblade Mob 2")
    fight_to((11809, -10680))
    gw.info("Killing Mindblade Mob 3")
    fight_along([(10555, -10746), (9166, -11161)])
    gw.info("Moving to spot two")
    fight_along([(10469, -10241), (12146, -10312)])
    fight_along([(12852, -9597), (13227, -9181)], range=EARSHOT)
    gw.info("Killing...")
    fight_to((13192, -9027), range=EARSHOT)
    gw.info("Killing Mindblade Mob 1")
    fight_to((13102, -9902), range=EARSHOT)
    gw.info("Killing Mindblade Mob 2")
    fight_along([(12702, -9263), (11573, -8295), (11150, -8305)], range=EARSHOT)
    gw.info("Killing Mindblade Mob 3")
    fight_along([(11850, -8248), (13077, -7583)], range=EARSHOT)
    gw.info("Moving to spot 3")
    fight_along([(13280, -9025), (13668, -12144), (12009, -13476)])
    gw.info("Killing Mindblade Mob 1")
    fight_to((13019, -12773))
    gw.info("Killing Mindblade Mob 2")
    fight_to((10652, -14686))
    gw.info("Killing Mindblade Mob 3")
    fight_to((11164, -13191))
    gw.info("Moving to spot 4")
    fight_along([(13646, -12643), (13938, -14000), (13736, -15558)])
    gw.info("Killing Mindblade Mob 1")
    fight_to((13938, -14000))
    gw.info("Killing Mindblade Mob 2")
    fight_along([(13575, -16756), (13736, -15558)])
    gw.sleep_about(1.5)
    gw.info("Killing Mindblade Mob 3")
    fight_to((13575, -16756))
    gw.info("Moving to spot 5")
    fight_along([(13736, -15558), (13938, -14000), (13646, -12643), (10641, -11650), (8618, -11218), (7515, -12059)])
    fight_along([(8327, -13146), (8272, -14002)])
    gw.info("Killing Mindblade Mob 1")
    fight_to((8283, -13214))
    gw.info("Killing Mindblade Mob 2")
    fight_along([(8098, -13962), (7496, -15081)])
    gw.info("Killing Mindblade Mob 3")
    fight_along([(8268, -13928), (7807, -12111), (9218, -11620)])
    gw.info("Moving to spot 6")
    fight_along([(7322, -12220), (6825, -13247), (7392, -14467), (6896, -15201), (5986, -14869)])
    gw.info("Killing Skeletons Mob")
    fight_along([(6971, -16245), (6519, -17280), (5980, -17888)])
    gw.info("Moving to spot 7")
    fight_along([(4806, -17454), (5980, -17888), (3839, -18881), (3074, -19617)])
    gw.info("Moving to spot 8")
    fight_along([(2421, -17792), (2268, -15530), (2168, -14641)], flag_heroes=True)
    gw.info("Moving to spot 9")
    fight_along([(2268, -15530), (2421, -17792), (3074, -19617), (3839, -18881), (5980, -17888), (7037, -17817)])
    fight_along([(7389, -19109), (8301, -19998), (8711, -20500), (9597, -19937)])
    gw.info("Kill Mindblade Spawns")
    fight_to((8711, -20500))
    gw.sleep_about(10)
    fight_to((8711, -20500))
    gw.info("Moving to Spot 10")
    fight_to((10264, -18524))
    gw.info("Moving to Monument to clear Terrorweb Dryders")
    fight_to((11160, -17710))
    gw.sleep_about(5)
    gw.info("Killing Mindblade Mob 1")
    fight_along([(12211, -17522), (11160, -17710)], range=1.5 * EARSHOT, loot=False)
    gw.info("Killing Mindblade Mob 2")
    fight_along([(10550, -18575), (11160, -17710)], range=1.5 * EARSHOT, loot=False)
    gw.sleep_about(7)
    gw.info("Killing Mindblade Mob 3")
    fight_along([(12211, -17522), (11160, -17710)], range=1.5 * EARSHOT, loot=False)
    gw.sleep_about(5)
    gw.info("Sweeping for Safety")
    fight_along([(12211, -17522), (11160, -17710), (10550, -18575)], range=1.5 * EARSHOT, loot=False)
    gw.sleep_about(5)
    fight_along([(12211, -17522), (11160, -17710), (10550, -18575)], range=1.5 * EARSHOT, loot=False)
    gw.sleep_about(5)
    gw.info("Picking Up Loot on Right Side")
    fight_to((12211, -17522))
    gw.items.pick_up_items(1.5 * EARSHOT)
    gw.info("Picking Up Loot at reaper")
    fight_to((11160, -17710))
    gw.items.pick_up_items(1.5 * EARSHOT)
    gw.info("Picking Up Loot on Left Side")
    fight_to((10550, -18575))
    gw.items.pick_up_items(1.5 * EARSHOT)
    fight_to((11160, -17710), range=1.5 * EARSHOT, loot=False)
    check_party()
    the_four_horsemen()


def the_four_horsemen():
    if not has_spirit_build():
        gw.info("The quest The Four Horsemen is left out: it needs the build for assassins or ritualists")
        return
    gw.info("Setting heroes & spirits up for quest")
    post_heroes(
        [
            (13153, -12503),
            (13795, -12084),
            (13413, -12219),
            (13414, -12808),
            (13697, -12538),
            (13689, -12910),
            (13987, -12807),
        ]
    )
    set_behaviours("fight")
    reaper = npc_near(PLANES_REAPER)
    cast_recall(reaper)
    for place, skills in [
        ((6768, -16996), [VAMPIRISM]),
        ((7235, -17161), [BLOODSONG]),
        ((7500, -17560), [PAIN]),
        ((6855, -17622), [SIGNET_OF_SPIRITS, ARMOR_OF_UNFEELING]),
    ]:
        move_along([place])
        for skill in skills:
            gw.skills.use_skill(skill)
    end_recall()
    gw.sleep(5)
    if not take_quest("THE_FOUR_HORSEMEN", PLANES_REAPER, ask=0x806A03):
        set_behaviours("guard")
        gw.party.call_all_back()
        return
    cast_recall(reaper)
    gw.info("Time to kite the Four Horsemen")
    if kite():
        end_recall()
        gather_at_reaper()
    set_behaviours("guard")
    stand_against_horsemen()

    gw.info("Parking Heroes out of loot range for chest.")
    gw.party.call_all_back()
    gw.party.flag_party((13153, -12503))
    move_along([(11210, -17560)])
    gw.items.pick_up_items(2 * SPIRIT)
    gw.info("Going to loot any drops on this side")
    move_along([(7685, -19340)])
    gw.items.pick_up_items(2 * SPIRIT)
    gw.info("Going back to reaper.")
    loot_chest([PLANES_REAPER])
    take_reward("THE_FOUR_HORSEMEN", PLANES_REAPER)
    to_labyrinth(PLANES_REAPER)
    ask_reaper(LABYRINTH_REAPER, "the Chaos Planes", [MENU, *TO_CHAOS_PLANES])
    check_party()


def set_behaviours(behaviour):
    for number in range(1, 8):
        gw.party.set_behaviour(number, behaviour)


def kite():
    """Leads the Horsemen past the spirits. False if the player died on the way."""
    for place, skill, pause in KITE:
        me = gw.agents.player()
        if not me.is_dead and me.health <= KITE_HEALTH:
            gw.info("Too little health to kite on")
            break
        try:
            gw.move.move_to(place)
            if skill is not None:
                gw.skills.use_skill(skill)
            gw.sleep(pause)
            gw.agents.check_alive()
        except gw.Error as error:
            if go_on_after(error):
                return False
    return True


def gather_at_reaper():
    """To the Labyrinth and back, as the heroes come along."""
    try:
        to_labyrinth(PLANES_REAPER, MENU)
    except gw.Error as error:
        go_on_after(error)
        gw.party.call_all_back()
        return
    gw.party.call_all_back()
    ask_reaper(LABYRINTH_REAPER, "the Chaos Planes", [MENU, *TO_CHAOS_PLANES])


def stand_against_horsemen():
    gw.info("Final stand against the Four Horsemen at the Reaper")
    posts = [(11076, -17974), (11563, -17492), (11744, -17898), (10867, -17746), (11420, -17833), (11240, -17213)]
    posts.append((10894, -17430))
    post_heroes(posts)
    until = gw.now() + STAND_FOR

    def fight():
        if gw.now() < until:
            move_along([(11210, -17560)])
            has_died = fight_here(range=1.5 * EARSHOT, loot=False)
            gw.sleep_about(5)
            if survive() or has_died:
                post_heroes(posts)
            return
        gw.info("Quest still not complete. Roaming for the last Horseman")
        gw.party.call_all_back()
        fight_along([(11200, -17615), (10000, -19630), (13800, -15800), (13730, -12820)])
        if not gw.quests.has_reward("THE_FOUR_HORSEMEN"):
            fight_along([(11555, -13500), (13432, -10358)])

    work_on("THE_FOUR_HORSEMEN", DEFENCE_LIMIT, fight)


def clear_spawning_pools():
    gw.step(6, STEPS, "Spawning Pools")
    call_ally()
    gw.info("Moving to Spawning Pools")
    fight_along([(10235, -19396), (8730, -20479), (7864, -19622), (6793, -17598), (3052, -19590), (2367, -16766)])
    fight_to((1922, -14866))
    gw.info("Moving to Spot 1")
    fight_along([(713, -14715), (1308, -14803), (-1171, -16802)], range=EARSHOT, flag_heroes=True)
    gw.info("Moving to Spot 2")
    fight_along([(-1480, -18462), (-2248, -18375), (-3597, -16722)], range=EARSHOT, flag_heroes=True)
    gw.info("Moving to Spot 3")
    fight_along([(-3484, -15522), (-4380, -14784), (-4873, -13979), (-5763, -12827)], range=EARSHOT, flag_heroes=True)
    gw.info("Moving to Spot 4")
    fight_along([(-7401, -11875), (-9322, -12164), (-10205, -12849), (-9322, -12164)], range=EARSHOT, flag_heroes=True)
    fight_along([(-10508, -11945), (-11924, -10782)], range=EARSHOT, flag_heroes=True)
    gw.info("Moving to Spot 5")
    fight_along([(-9322, -12164), (-13390, -12545), (-12502, -13592), (-11998, -14098)], range=EARSHOT, flag_heroes=True)
    fight_to((-12302, -15274), range=EARSHOT, flag_heroes=True)
    gw.info("Moving to Spot 6")
    fight_along([(-12492, -16163), (-13533, -16502), (-14297, -17125), (-13563, -17632)], range=EARSHOT, flag_heroes=True)
    fight_to((-12874, -18019), range=EARSHOT, flag_heroes=True)
    gw.info("Moving to Spot 7")
    fight_along([(-11432, -18087), (-10381, -17482), (-9931, -17845), (-9342, -20193)], range=EARSHOT, flag_heroes=True)
    gw.info("Moving to Monument to clear Terrorweb Dryders")
    push_along([(-8067, -19658)])
    fight_here(range=1.25 * EARSHOT, flag_heroes=True, loot=False)
    gw.info("Move to protect reaper")
    push_along([(-7316, -19514)])
    fight_here(range=EARSHOT, flag_heroes=True, loot=False)
    fight_along([(-6254, -20456), (-5280, -19470), (-6340, -18499)], range=EARSHOT, flag_heroes=True, loot=False)
    fight_to((-6962, -19505), range=EARSHOT, flag_heroes=True, loot=False)
    gw.info("Picking Up Loot")
    gw.items.pick_up_items(1.5 * EARSHOT)
    fight_to((-7102, -19484), range=EARSHOT, flag_heroes=True, loot=False)
    gw.items.pick_up_items(1.5 * EARSHOT)
    fight_to((-5280, -19470), range=EARSHOT, flag_heroes=True, loot=False)
    gw.items.pick_up_items(1.5 * EARSHOT)
    fight_along([(-6340, -18499), (-6962, -19505)], range=EARSHOT, flag_heroes=True, loot=False)
    gw.items.pick_up_items(1.5 * EARSHOT)
    check_party()
    terrorweb_queen()


def terrorweb_queen():
    if not take_quest("TERRORWEB_QUEEN", POOLS_REAPER, ask=0x806B03):
        gw.party.call_all_back()
        return to_labyrinth(POOLS_REAPER, MENU)
    gw.info("Clearing Exterior")
    fight_along([(-8585, -19681), (-9400, -17320), (-10559, -17253), (-11617, -17931), (-12004, -17412), (-13004, -16973)])
    gw.info("Moving to Queen")
    fight_along([(-12526, -16388), (-12422, -15861)], range=EARSHOT, flag_heroes=True)
    gw.info("Moving back to reaper & parking heroes")
    fight_to((-11447, -17260))
    gw.party.flag_party((-14324, -17073))
    fight_along([(-9400, -17320), (-8585, -19681), (-6962, -19505)])
    loot_chest([(-6736, -19084)])
    take_reward("TERRORWEB_QUEEN", POOLS_REAPER)
    to_labyrinth(POOLS_REAPER)
    check_party()


def clear_bone_pits():
    gw.step(7, STEPS, "Bone Pits")
    call_ally()
    ask_reaper(LABYRINTH_REAPER, "the Chaos Planes", [MENU, *TO_CHAOS_PLANES])
    fight_to((13653, -16965))
    gw.info("Let us make sure reaper is ok before proceeding.")
    fight_along([(12564, -17553), (11306, -17893)])
    gw.sleep_about(10)
    fight_along([(10430, -18514), (11306, -17893)])
    gw.sleep(10)
    gw.info("Moving to Bone Pits")
    fight_along([(13653, -16965), (13926, -13717), (13403, -10107)])
    gw.info("Moving to Spot 1")
    fight_along([(12928, -7262), (12037, -5339), (10951, -3185)])
    gw.info("Moving to Spot 2")
    fight_to((11503, -1978))
    fight_along([(10331, -63), (11141, 87)], range=1.1 * EARSHOT)
    gw.info("Moving to Spot 3")
    fight_along([(11953, -617), (12904, -850), (13601, -397), (14240, -165), (14437, 661), (14507, 1522)], range=1.1 * EARSHOT)
    fight_to((14214, 2627), range=1.1 * EARSHOT)
    gw.info("Moving to Spot 4")
    fight_along([(15012, 3185), (15732, 2686), (15756, 1806)], range=1.1 * EARSHOT)
    gw.info("Moving to Spot 5")
    fight_along([(15775, 840), (15442, 198), (13277, 1171), (13741, 3481), (12702, 1854)])
    gw.info("Moving to Spot 6")
    fight_along([(12325, 3612), (13305, 5036), (14020, 7369), (15497, 6824), (15092, 4850), (15497, 6824), (14020, 7369)])
    fight_along([(13305, 5036), (12291, 4345)])
    gw.info("Moving to Spot 7")
    fight_along([(11763, 5315), (11964, 7474), (11228, 7159)])
    gw.info("Moving to Spot 8")
    fight_along([(10333, 4245), (9743, 5146)])
    gw.info("Moving to Monument to clear Terrorweb Dryders")
    fight_along([(10076, 6717), (9145, 6561), (8759, 6314)])
    move_along([(8759, 6314)])
    gw.sleep_about(5)
    check_party()
    imprisoned_spirits()


def imprisoned_spirits():
    recalls = has_spirit_build()
    if recalls:
        heroes = [hero.agent for hero in gw.party.heroes() if hero.number == RECALL_HERO]
        cast_recall(next(iter(heroes), None))
    gw.info("Setting heroes up for quest")
    posts = [(12691, 4865), (12520, 3880), (12658, 4351), (12209, 4104), (12233, 4590), (12851, 3908)]
    posts.append((13070, 4352))
    post_heroes(posts)
    gw.sleep_about(30)
    if not take_quest("IMPRISONED_SPIRITS", PITS_REAPER, ask=0x806903):
        gw.party.call_all_back()
        to_labyrinth(PITS_REAPER, MENU)
        end_recall()
        return
    if not (recalls and end_recall()):
        # The original only gets there with Recall. This is the way that it goes back later
        move_along([(9233, 7416), (10058, 8105), (11228, 7159), (11964, 7474), (11763, 5315)])
    move_along([(13136, 4753)])
    gw.info("Killing waves of Dryders and Skeletons")
    defend("IMPRISONED_SPIRITS", posts, (13136, 4753), 5, range=EARSHOT, loot=False)
    gw.info("Picking up Loot")
    gw.items.pick_up_items(1.5 * EARSHOT)
    move_along([(12388, 3054)])
    gw.items.pick_up_items(1.5 * EARSHOT)
    gw.info("Parking Heroes out of loot range for chest.")
    gw.party.call_all_back()
    gw.sleep_about(0.25)
    gw.party.flag_party((12799, 2226))
    gw.info("Going back to reaper for quest turn-in and chest.")
    loot_chest([(11763, 5315), (11964, 7474), (11228, 7159), (10058, 8105), (9233, 7416), (8759, 6314)])
    take_reward("IMPRISONED_SPIRITS", PITS_REAPER)
    to_labyrinth(PITS_REAPER)
    check_party()


def clear_twin_serpent_mountains():
    gw.step(8, STEPS, "Twin Serpent Mountains")
    gw.info("Moving to Twin Serpent Mountains")
    fight_along([(-4922, 13288), (-127, 13346), (1077, 12548), (1218, 10407), (2143, 10472), (3031, 10071), (3538, 7483)])
    fight_along([(4144, 5637), (3131, 5571), (2179, 4514), (1545, 4634), (217, 3801)])
    fight_through_traps([(412, 1324), (1835, 2562)])
    gw.info("Killing Worm 1")
    fight_through_traps([(2968, 2616), (3030, 2259), (2684, 1457), (3820, 1178)])
    gw.info("Killing Worm 2")
    fight_through_traps([(4608, 1467)])
    gw.info("Killing Worm 3")
    fight_through_traps([(5453, 602)])
    gw.info("Taking shorter path")
    gw.info("Moving to Spot 1")
    fight_through_traps([(4844, -2010)])
    gw.info("Clear Traps for Heroes")
    trigger_traps((4850, -1613), [(4080, -1885)])
    gw.info("Moving to Spot 2")
    fight_through_traps([(3106, -2463)])
    gw.info("Clear Traps for Heroes")
    trigger_traps((3212, -2281), [(2150, -2710)])
    gw.info("Moving to Spot 3")
    fight_through_traps([(-854, -3370)])
    gw.info("Clear Traps for Heroes")
    trigger_traps((-657, -3100), [(-1400, -3908)])
    gw.info("Moving to Spot 4")
    fight_through_traps([(-3901, -5809), (-4281, -5058)])
    gw.info("Clear Traps for Heroes")
    trigger_traps((-4281, -5058), [(-5032, -4363), (-4281, -5058)])
    fight_through_traps([(-4649, -5910)], loot=False)
    gw.info("Moving to Spot 5")
    fight_through_traps([(-4281, -5058), (-5334, -4614)], loot=False)
    gw.info("Clear Traps for Heroes")
    trigger_traps((-5334, -4614), [(-5866, -4621)])
    fight_through_traps([(-6421, -6062), (-7086, -6240)], loot=False)
    gw.info("Clear Traps for Heroes")
    trigger_traps((-7086, -6240), [(-7418, -5871)])
    gw.info("Moving to Monument to clear Terrorweb Dryders")
    fight_through_traps([(-7418, -5871), (-7284, -4115), (-8150, -4800)], loot=False)
    trigger_traps((-7988, -4615), [(-8317, -5353)])
    fight_here(range=1.25 * EARSHOT, loot=False)
    gw.sleep(5)
    gw.party.flag_party((-8317, -5353))
    gw.items.pick_up_items(EARSHOT)
    gw.party.call_all_back()
    check_party()
    demon_assassin()


def demon_assassin():
    move_along([(-8208, -5241)])
    gw.info("Setting heroes up for quest")
    posts = [(-4629, -5282), (-4928, -5373), (-4535, -5765), (-4898, -5730), (-4792, -6052), (-5288, -5621)]
    posts.append((-5165, -6047))
    post_heroes(posts)
    gw.sleep_about(16)
    if not take_quest("DEMON_ASSASSIN", SERPENTS_REAPER, ask=0x806803):
        gw.party.call_all_back()
        return to_labyrinth(SERPENTS_REAPER, MENU)
    move_along([(-4742, -5531)])
    gw.info("Killing the Slayer")
    defend("DEMON_ASSASSIN", posts, (-4742, -5531), 2.5, range=1.5 * EARSHOT, loot=False)
    gw.info("Waiting for the waves of Dryders")
    gw.sleep_about(50)
    gw.info("Killing Dryders")
    until = gw.now() + DRYDERS_LIMIT
    while gw.agents.foes_in_range(2.35 * EARSHOT) > 0:
        if gw.now() > until:
            gw.warn("Some foes are left, but the party does not get to them. Going on")
            break
        move_along([(-4629, -5282)])
        fight_here(range=1.5 * EARSHOT, loot=False)
        gw.sleep_about(5)
    gw.info("Picking up Loot")
    gw.items.pick_up_items(1.5 * EARSHOT)
    move_along([(-4742, -5531)])
    gw.party.call_all_back()
    gw.sleep_about(0.25)
    gw.info("Parking Heroes out of loot range for chest.")
    gw.party.flag_party((-381, -2955))
    loot_chest([(-7055, -5970), (-8426, -5685)])
    take_reward("DEMON_ASSASSIN", SERPENTS_REAPER)
    to_labyrinth(SERPENTS_REAPER)
    check_party()


def escort_of_souls():
    gw.step(9, STEPS, "Escort of Souls")
    gw.info("Setting heroes up for quest")
    gw.party.flag_party((-5190, 8820))
    gw.sleep_about(16)
    if not take_quest("ESCORT_OF_SOULS", LABYRINTH_REAPER, ask=0x806C03):
        gw.party.call_all_back()
        return
    move_along([(-5190, 8820)])
    gw.party.call_all_back()
    fight_to((-5190, 8820))
    fight_to((-5761, 8496))
    fight_to((-8720, 5614))
    fight_to((-7358, 3543))
    move_along([(-7700, 2290)])
    fight_to((-7700, 2290))
    fight_to((-9457, 2155))
    fight_to((-12610, 886))
    fight_to((-12122, 968))
    # Before the souls come, as they are NPCs too
    mayor = npc_near(MAYOR)
    gw.info("Waiting for the souls to come to the Vale")
    work_on("ESCORT_OF_SOULS", ESCORT_LIMIT, lambda: gw.sleep_about(5))
    take_reward("ESCORT_OF_SOULS", (mayor and gw.agents.agent(mayor)) or MAYOR)
    gw.info("Moving back to the Labyrinth")
    move_along([(-13766, 1311), (-13550, 4930)])
    to_labyrinth(VALE_REAPER)
    check_party()


def unwanted_guests():
    gw.step(10, STEPS, "Unwanted Guests")
    gw.info("Setting heroes up for quest")
    gw.party.flag_party((-7362, 14283))
    gw.info("Waiting 20 seconds for life spirits to expire")
    gw.sleep_about(20)
    if not take_quest("UNWANTED_GUESTS", LABYRINTH_REAPER, ask=0x806703):
        gw.party.call_all_back()
        return
    work_on("UNWANTED_GUESTS", GUESTS_LIMIT, kill_keepers)
    take_reward("UNWANTED_GUESTS", LABYRINTH_REAPER)
    check_party()


def kill_keepers():
    """One round to all six Keepers of Souls, past the Vengeful Aatxes that walk around."""
    gw.info("Moving to the Forgotten Vale")
    ask_reaper(LABYRINTH_REAPER, "the Forgotten Vale", [MENU, 0x8A, 0x91])
    gw.party.call_all_back()
    move_along([(-13783, 1170), (-12610, 886), (-7643, 2332), (-7400, 3630), (-7760, 4130)])
    wait_for_aatxe((-6390, 7858))
    push_along([(-8670, 5690)])
    gw.info("Killing Keeper of Souls 1")
    kill_keeper()
    fight_to((-8670, 5690))
    fight_to((-5233, 8960))
    move_along([(-5233, 8961), (-6250, 10390)])
    wait_for_aatxe((-4673, 11711), range=COMPASS - 1000)
    gw.sleep_about(10)
    wait_for_aatxe((-2436, 10363), range=COMPASS - 1000)
    gw.info("Aggro killable mobs away from Vengeful Aatxe path")
    gw.party.flag_party((-6250, 10390))
    push_along([(-4410, 11472), (-6250, 10390)])
    gw.sleep_about(5)
    gw.party.call_all_back()
    fight_here(range=1.25 * EARSHOT, loot=False)
    move_along([(-6250, 10390)])
    fight_here(range=1.25 * EARSHOT, loot=False)
    gw.sleep_about(10)
    wait_for_aatxe((-4673, 11711), range=COMPASS - 1000)
    gw.sleep_about(10)
    wait_for_aatxe((-2436, 10363), range=COMPASS - 1000)
    push_along([(-4410, 11472), (-3568, 10770)])
    gw.info("Killing Keeper of Souls 2")
    kill_keeper(SPIRIT)
    fight_to((-3350, 10555))
    move_along([(-5722, 12758), (-4886, 13309), (-4480, 13320)])
    wait_for_aatxe((-4480, 13320), distance=2 * EARSHOT)
    wait_for_aatxe((-10, 13312))
    push_along([(-1046, 13343)])
    gw.info("Killing Keeper of Souls 3")
    kill_keeper(SPIRIT)
    fight_to((-1046, 13343))
    fight_to((224, 13362))
    move_along([(915, 12787)])
    wait_for_aatxe((1875, 10465), distance=EARSHOT)
    wait_for_aatxe((-180, 9400), distance=EARSHOT)
    push_along([(2422, 10322)])
    gw.info("Killing Keeper of Souls 4")
    kill_keeper(SPIRIT)
    fight_to((2422, 10322))
    move_along([(1200, 10700)])
    fight_to((224, 13362))
    move_along([(-1167, 13345), (-4886, 13309), (-5722, 12758)])
    ask_reaper(LABYRINTH_REAPER, "the Twin Serpent Mountains", [MENU, 0x87, 0x8E])
    fight_through_traps([(-3757, -5800), (-175, -2678), (4660, -2347), (5371, 300), (2753, 2853)])
    move_along([(1850, 2410)])
    wait_for_aatxe((-1882, 1820), distance=EARSHOT)
    gw.sleep_about(5)
    gw.info("Aggro killable mobs away from Vengeful Aatxe path")
    gw.party.flag_party((1850, 2410))
    push_along([(367, 1623), (1850, 2410)])
    gw.sleep(2.5)
    gw.party.call_all_back()
    fight_here(range=1.25 * EARSHOT, loot=False)
    gw.party.flag_party((1850, 2410))
    gw.sleep_about(2.5)
    gw.party.call_all_back()
    fight_here(range=1.25 * EARSHOT, loot=False)
    gw.party.flag_party((1850, 2410))
    gw.sleep_about(5)
    wait_for_aatxe((-1882, 1820), distance=EARSHOT)
    gw.party.call_all_back()
    push_along([(-214, 2775), (267, 3575)])
    gw.info("Killing Keeper of Souls 5")
    kill_keeper(SPIRIT)
    fight_to((267, 3575))
    gw.items.pick_up_items(SPIRIT)
    fight_along([(-3436, 1260), (-3184, 4456)])
    move_along([(-2690, 5115)])
    wait_for_aatxe((-1255, 6500))
    wait_for_aatxe((980, 7740))
    push_along([(-630, 6415)])
    gw.info("Killing Keeper of Souls 6")
    kill_keeper()
    fight_along([(-630, 6415), (-1255, 6500), (-1380, 10396), (-5703, 12732)])


def kill_keeper(range=COMPASS):
    keepers = [foe for foe in gw.agents.foes(range) if foe.model == KEEPER_OF_SOULS]
    if keepers:
        fight_to(keepers[0])


def wait_for_aatxe(point, range=COMPASS, distance=NEARBY):
    """Waits until the Vengeful Aatxe in sight has walked to a point. They are too strong to fight."""
    gw.info("Waiting for a Vengeful Aatxe to walk away")
    until = gw.now() + AATXE_LIMIT
    while aatxes := [foe for foe in gw.agents.foes(range) if foe.model == VENGEFUL_AATXE]:
        if aatxes[0].distance_to(point) <= distance:
            return
        if gw.now() > until:
            gw.warn(f"No Vengeful Aatxe came to {point}. Going on")
            return
        gw.sleep_about(1)
        survive()
