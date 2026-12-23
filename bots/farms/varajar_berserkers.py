"""Gathers the Norn berserkers of Varajar Fells and kills them with Hundred Blades and Whirlwind Attack.

Ported from src/farms/VarajarBerserkers.au3 of BotsHub, by GitHub Copilot, Copyright 2026, Apache License 2.0. Changed:
written in Python for Rust4GW, without the log for finding mistakes and without opening the panels of the heroes.
"""

import gw
from gw import NEARBY

WAY_OUT = [(222, 756), (-1435, 1217)]

# The skills of the builds in the JSON file
I_AM_UNSTOPPABLE = 1
PROTECTORS_DEFENSE = 2
SOLDIERS_DEFENSE = 3
EBON_BATTLE_STANDARD = 4
HUNDRED_BLADES = 5
WHIRLWIND_ATTACK = 6
UNSEEN_FURY = 7
SHROUD_OF_DISTRESS = 8

MARGRID = 1
EDGE_OF_EXTINCTION = 1
WINNOWING = 4

MORGAHN = 2
ENDURING_HARMONY = 1
MAKE_HASTE = 2
BLADETURN_REFRAIN = 3
ANTHEM_OF_FLAME = 4
VOCAL_WAS_SOGOLON = 7

KOSS = 3
MEAT_SHIELDS = [4, 5, 6, 7]

# GWA2_ID_Skills.au3: ID_INCOMING, ID_FALL_BACK and both for PvP
SPEED_SKILLS = (1596, 1595, 2879, 3037)

# From this point of the way there, the meat shields go to a dangerous group, so that it does not kill Margrid and Morgahn
SEND_MEAT_SHIELDS_FROM = (-3944, -4781)
MEAT_SHIELDS_AT = (-6998, -2526)
# Where the first three heroes are out of the way and pick up nothing
HEROES_AWAY = (-2300, 550)

FULL_ADRENALINE = 130
ADRENALINE_LIMIT = 8
# With fewer kills they had not come together
FEWEST_KILLS = 15

WAY_THERE = [
    (-2252, 831), (-2269, 796), (-2312, 727), (-2351, 661), (-2389, 594), (-2426, 528), (-2465, 460), (-2513, 397),
    (-2561, 335), (-2608, 274), (-2653, 216), (-2702, 153), (-2749, 92), (-2792, 27), (-2831, -42), (-2867, -111),
    (-2903, -179), (-2939, -247), (-2977, -319), (-3013, -386), (-3046, -455), (-3076, -525), (-3106, -598),
    (-3133, -669), (-3162, -744), (-3184, -813), (-3203, -894), (-3222, -969), (-3234, -1044), (-3245, -1119),
    (-3257, -1196), (-3269, -1276), (-3280, -1354), (-3292, -1430), (-3304, -1510), (-3315, -1588), (-3327, -1663),
    (-3338, -1739), (-3334, -1818), (-3317, -1895), (-3297, -1969), (-3271, -2043), (-3243, -2109), (-3221, -2162),
    (-3194, -2217), (-3167, -2270), (-3139, -2324), (-3107, -2386), (-3072, -2456), (-3038, -2522), (-3003, -2590),
    (-2966, -2662), (-2931, -2731), (-2896, -2799), (-2880, -2869), (-2850, -2937), (-2815, -3005), (-2780, -3073),
    (-2743, -3146), (-2708, -3213), (-2673, -3282), (-2649, -3356), (-2643, -3432), (-2668, -3509), (-2707, -3575),
    (-2733, -3645), (-2766, -3714), (-2812, -3775), (-2866, -3831), (-2925, -3881), (-2987, -3930), (-3049, -3976),
    (-3122, -4001), (-3194, -4026), (-3263, -4060), (-3331, -4096), (-3380, -4152), (-3424, -4217), (-3468, -4281),
    (-3513, -4348), (-3557, -4411), (-3603, -4473), (-3653, -4531), (-3708, -4591), (-3763, -4644), (-3823, -4691),
    (-3885, -4736), (-3947, -4777), (-3944, -4781), (-4003, -4787), (-4083, -4795), (-4162, -4795), (-4238, -4794),
    (-4312, -4791), (-4391, -4788), (-4468, -4784), (-4547, -4778), (-4623, -4772), (-4701, -4759), (-4777, -4746),
    (-4852, -4732), (-4923, -4717), (-5002, -4700), (-5080, -4678), (-5155, -4655), (-5228, -4631), (-5300, -4605),
    (-5373, -4580), (-5445, -4555), (-5517, -4530), (-5593, -4501), (-5648, -4478), (-5702, -4454), (-5763, -4426),
    (-5838, -4392), (-5906, -4360), (-5974, -4324), (-6046, -4284), (-6108, -4245), (-6177, -4201), (-6243, -4159),
    (-6306, -4119), (-6373, -4077), (-6440, -4035), (-6506, -3997), (-6575, -3959), (-6643, -3923), (-6712, -3890),
    (-6776, -3859), (-6844, -3826), (-6918, -3803), (-6992, -3784), (-7067, -3768), (-7143, -3756), (-7224, -3750),
    (-7300, -3749), (-7384, -3751), (-7460, -3755), (-7498, -3717), (-7558, -3704), (-7634, -3712), (-7713, -3723),
    (-7787, -3735), (-7859, -3749), (-7937, -3763), (-8014, -3777), (-8092, -3792), (-8168, -3806), (-8247, -3822),
    (-8317, -3839), (-8403, -3862), (-8478, -3885), (-8550, -3910), (-8619, -3937), (-8690, -3966), (-8762, -3997),
    (-8831, -4027), (-8903, -4061), (-8955, -4086), (-9010, -4114), (-9059, -4139), (-9110, -4165), (-9162, -4192),
    (-9214, -4218), (-9269, -4247), (-9320, -4273), (-9371, -4299), (-9426, -4327), (-9474, -4352), (-9526, -4379),
    (-9576, -4406), (-9631, -4434), (-9678, -4459), (-9737, -4489), (-9788, -4516), (-9839, -4543), (-9890, -4570),
    (-9944, -4598), (-9995, -4624), (-10046, -4651), (-10099, -4679), (-10147, -4704), (-10199, -4731),
    (-10251, -4758), (-10306, -4787), (-10359, -4814), (-10410, -4841), (-10463, -4868), (-10514, -4895),
    (-10566, -4922), (-10617, -4949), (-10644, -5086), (-10693, -5119), (-10741, -5152), (-10788, -5185),
    (-10835, -5218), (-10882, -5252), (-10932, -5288), (-10979, -5321), (-11026, -5355), (-11076, -5392),
    (-11122, -5426), (-11168, -5460), (-11215, -5494), (-11263, -5528), (-11312, -5563), (-11355, -5593),
    (-11406, -5628), (-11452, -5659), (-11501, -5691), (-11552, -5725), (-11597, -5754), (-11650, -5788),
    (-11702, -5822), (-11749, -5853), (-11796, -5884), (-11845, -5916), (-11892, -5946), (-11945, -5979),
    (-11991, -6008), (-12045, -6041), (-12093, -6072), (-12145, -6104), (-12193, -6135), (-12242, -6165),
    (-12292, -6195), (-12342, -6225), (-12393, -6252), (-12445, -6281), (-12494, -6309), (-12544, -6338),
    (-12596, -6367), (-12646, -6396), (-12699, -6426), (-12752, -6456), (-12802, -6485), (-12852, -6513),
    (-12903, -6542), (-12953, -6571), (-13003, -6599), (-13000, -6620),
]

CIRCLE = [
    (-13000, -6620), (-13372, -6519), (-13448, -6494), (-13515, -6469), (-13591, -6439), (-13663, -6409),
    (-13740, -6378), (-13803, -6350), (-13873, -6314), (-13945, -6277), (-14015, -6242), (-14087, -6205),
    (-14156, -6170), (-14226, -6134), (-14291, -6101), (-14362, -6065), (-14433, -6029), (-14499, -5995),
    (-14568, -5954), (-14628, -5908), (-14689, -5856), (-14741, -5804), (-14795, -5750), (-14852, -5693),
    (-14908, -5637), (-14963, -5582), (-15016, -5529), (-15070, -5474), (-15125, -5420), (-15172, -5360),
    (-15207, -5292), (-15215, -5218), (-15207, -5138), (-15239, -5067), (-15272, -4998), (-15267, -4941),
    (-15300, -4874), (-15360, -4846), (-15419, -4809), (-15473, -4754), (-15541, -4710), (-15618, -4689),
    (-15693, -4673), (-15768, -4659), (-15846, -4646), (-15923, -4641), (-15998, -4644), (-16074, -4648),
    (-16148, -4659), (-16226, -4672), (-16300, -4686), (-16373, -4702), (-16453, -4720), (-16528, -4738),
    (-16597, -4754), (-16680, -4777), (-16755, -4800), (-16827, -4827), (-16896, -4859), (-16970, -4893),
    (-17035, -4924), (-17107, -4960), (-17176, -4995), (-17245, -5031), (-17313, -5067), (-17368, -5097),
    (-17449, -5140), (-17509, -5172), (-17583, -5211), (-17655, -5246), (-17726, -5279), (-17798, -5313),
    (-17863, -5343), (-17936, -5378), (-18006, -5410), (-18072, -5442), (-18140, -5474), (-18215, -5509),
    (-18280, -5539), (-18350, -5572), (-18425, -5607), (-18500, -5643), (-18569, -5675), (-18640, -5708),
    (-18709, -5741), (-18780, -5776), (-18836, -5805), (-18907, -5846), (-18974, -5894), (-19034, -5944),
    (-19088, -6001), (-19139, -6064), (-19184, -6125), (-19230, -6188), (-19274, -6256), (-19294, -6323),
    (-19299, -6402), (-19332, -6473), (-19365, -6544), (-19391, -6615), (-19411, -6689), (-19422, -6770),
    (-19434, -6844), (-19480, -6910), (-19522, -6970), (-19547, -7046), (-19499, -7097), (-19420, -7098),
    (-19347, -7120), (-19285, -7166), (-19219, -7210), (-19154, -7251), (-19089, -7292), (-19023, -7334),
    (-18957, -7374), (-18888, -7409), (-18816, -7441), (-18755, -7461), (-18680, -7478), (-18589, -7496),
    (-18521, -7507), (-18439, -7518), (-18361, -7529), (-18280, -7522), (-18207, -7509), (-18127, -7496),
    (-18053, -7484), (-17974, -7470), (-17902, -7472), (-17823, -7469), (-17753, -7437), (-17687, -7400),
    (-17625, -7366), (-17555, -7329), (-17478, -7303), (-17402, -7314), (-17339, -7343), (-17260, -7379),
    (-17193, -7415), (-17127, -7455), (-17059, -7498), (-16994, -7538), (-16932, -7578), (-16868, -7623),
    (-16807, -7668), (-16743, -7717), (-16681, -7728), (-16614, -7684), (-16555, -7640), (-16498, -7592),
    (-16442, -7538), (-16386, -7481), (-16330, -7423), (-16277, -7365), (-16219, -7311), (-16148, -7283),
    (-16076, -7254), (-16014, -7211), (-15944, -7183), (-15872, -7154), (-15801, -7125), (-15729, -7097),
    (-15686, -7080), (-15653, -7067),
]


def run(gw):
    gw.travel.leave_outpost(WAY_OUT, "VARAJAR_FELLS")
    gw.step(1, 5, "Going to the berserkers")
    switch_speed_skills(True)
    go_there()
    gw.step(2, 5, "Getting ready")
    get_ready()
    gw.step(3, 5, "Gathering the berserkers")
    gather()
    gw.step(4, 5, "Killing them")
    kills = kill()
    gw.info(f"Killed {kills} berserkers")
    gw.step(5, 5, "Picking up loot")
    # At once: those that come late can kill the player
    pick_up_loot()
    if kills < FEWEST_KILLS:
        raise gw.Error(f"only {kills} berserkers were killed at once")
    gw.sleep_about(1)
    pick_up_loot()


def switch_speed_skills(on):
    """Whether the first three heroes use "Incoming!" and "Fall Back!" by themselves."""
    for hero in gw.party.heroes():
        if hero.number in (MARGRID, MORGAHN, KOSS):
            bar = gw.skills.skillbar(hero.number)
            slots = [slot for slot, place in enumerate(bar, start=1) if place.skill in SPEED_SKILLS]
            if slots:
                gw.party.switch_skills(hero.number, slots, on)


def go_there():
    casters = [hero for hero in gw.party.heroes() if hero.number in (MARGRID, MORGAHN)]

    def check_casters():
        for hero in casters:
            agent = gw.agents.agent(hero.agent) if hero.agent is not None else None
            if agent is not None and agent.is_dead:
                raise gw.Error(f"{hero.name} died on the way")

    for point in WAY_THERE:
        check_casters()
        gw.move.run_to(point, while_running=check_casters)
        if point == SEND_MEAT_SHIELDS_FROM:
            for hero in MEAT_SHIELDS:
                gw.party.flag_hero(hero, MEAT_SHIELDS_AT)
            # Until that group fights them
            gw.sleep_about(5)
            gw.agents.check_alive()


def get_ready():
    # The berserkers only stay together if the player has no other skill for speed than "Make Haste!"
    switch_speed_skills(False)
    # Until all heroes are there
    gw.sleep_about(3)
    gw.skills.use_hero_skill(MARGRID, EDGE_OF_EXTINCTION)
    gw.skills.use_hero_skill(MARGRID, WINNOWING)
    gw.sleep_about(0.5)

    me = gw.agents.player()
    gw.skills.use_hero_skill(MORGAHN, VOCAL_WAS_SOGOLON)
    gw.sleep(0.2)
    # First, as it makes "Make Haste!" last longer
    gw.skills.use_hero_skill(MORGAHN, ENDURING_HARMONY, me)
    gw.skills.use_skill(SHROUD_OF_DISTRESS)
    gw.sleep_about(1)
    for skill in (MAKE_HASTE, ANTHEM_OF_FLAME, BLADETURN_REFRAIN):
        gw.skills.use_hero_skill(MORGAHN, skill, me)
    gw.sleep_about(0.5)

    for hero in (MARGRID, MORGAHN, KOSS):
        gw.party.flag_hero(hero, HEROES_AWAY)
    gw.sleep_about(0.5)
    gw.agents.check_alive()


def gather():
    start = gw.now()
    is_unstoppable = False
    for point in CIRCLE[:-1]:
        # Goes on without having arrived if something is in the way, as the original
        gw.move.run_through(point, timeout=20, spread=0)
        if not is_unstoppable and gw.now() - start >= 7:
            gw.skills.use_skill(I_AM_UNSTOPPABLE)
            is_unstoppable = True
    gw.move.run_to(CIRCLE[-1])


def kill():
    """How many died of the strike."""
    for skill in (PROTECTORS_DEFENSE, SOLDIERS_DEFENSE, EBON_BATTLE_STANDARD):
        gw.skills.use_skill(skill)
    # They come together before they are blinded, and once more after it
    gw.sleep_about(2)
    gw.skills.use_skill(I_AM_UNSTOPPABLE)
    gw.skills.use_skill(UNSEEN_FURY)
    gw.sleep_about(2)
    before = gw.agents.foes_in_range(NEARBY)
    gw.skills.use_skill(HUNDRED_BLADES)

    target = next(iter(gw.agents.foes()), None)
    if target is None:
        gw.agents.check_alive()
        raise gw.Error("there are no berserkers")
    gw.agents.change_target(target)
    until = gw.now() + ADRENALINE_LIMIT
    while not has_full_adrenaline() and gw.now() < until:
        gw.agents.check_alive()
        gw.agents.attack(target)
        gw.sleep_about(0.15)
    if has_full_adrenaline():
        before = gw.agents.foes_in_range(NEARBY)
        gw.skills.use_skill(WHIRLWIND_ATTACK, target)
    else:
        gw.warn("There was not enough adrenaline for Whirlwind Attack")

    gw.sleep_about(0.5)
    gw.agents.check_alive()
    # One that comes late must not make it less than none
    return max(before - gw.agents.foes_in_range(NEARBY), 0)


def has_full_adrenaline():
    return gw.skills.skillbar()[WHIRLWIND_ATTACK - 1].adrenaline >= FULL_ADRENALINE


def pick_up_loot():
    # The original never takes green items here
    gw.items.pick_up_items(leave=["green"])
    gw.agents.check_alive()
