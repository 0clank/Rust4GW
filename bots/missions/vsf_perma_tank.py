"""Runs under Shadow Form to Justiciar Thommis in Slavers' Exile, and holds the foes at a wall while the heroes kill them.

Ported from src/missions/VSF Perma Tank.au3 of BotsHub, by GitHub Copilot, Copyright 2026, Apache License 2.0. Changed: written in Python for
Rust4GW, without the log for finding mistakes and without the search for the edge of the aggro, which the original has switched
off.
"""

import math

import gw

VERDANT_CASCADES = "VERDANT_CASCADES"
SLAVERS_EXILE = "SLAVERS_EXILE"
WING = "SLAVERS_EXILE_LVL_1"

WAY_OUT = [(-23200, 7100), (-22735, 6339)]
# Where the heroes wait while the player runs
HEROES_WAIT = (-22020, 6138)
TO_THE_BRIDGE = [
    (-22020, 6138),
    (-18545, 5693),
    (-14268, 4803),
    (-10689, 3093),
    (-6900, 893),
    (-4112, -2102),
    (-714, -4605),
    (2910, -4565),
    (6002, -1876),
    (9778, -3600),
]
# To the left past the trolls
OVER_THE_BRIDGE = [
    (10002, -5389),
    (10715, -6556),
    (11869, -6143),
    (12641, -5099),
    (13459, -3897),
    (14359, -3042),
    (15212, -2231),
]
TO_SLAVERS_EXILE = [(20132, -3774), (22425, -7102), (24526, -10364), (25729, -9360)]
SLAVERS_ENTRANCE = (25729, -9360)
TO_THE_WING = [(-16797, 9251), (-17835, 12524)]
WING_ENTRANCE = (-18300, 12527)
WING_TRIES = 4

HERO_WALL = (-13520, -16160)
BRIDGE = (-11757, -15111)
DRAWING = [(-11547, -13364), (-13529, -11087), (-14341, -8564), (-17100, -7936), (-18587, -9992)]
TO_THE_ANCHOR = [(-17953, -11478), (-16539, -14094), (-14494, -15488), (-14464, -15512)]
TO_THE_WALL = [(-14321, -15813), (-14283, -15740)]

# The skills of the build in the JSON file
GLYPH_OF_SWIFTNESS = 1
SHADOW_FORM = 2
SHROUD_OF_DISTRESS = 3
DWARVEN_STABILITY = 4
DARK_ESCAPE = 5
I_AM_UNSTOPPABLE = 7
HEART_OF_SHADOW = 8

FROZEN_SOIL = 8
FROZEN_SOIL_EVERY = 60
# GWA2_ID.au3: ID_STONE_SUMMIT_PRIEST, ID_STONE_SUMMIT_DREAMER, ID_STONE_SUMMIT_DEFENDER, in the order to kill them
MONKS = [6549, 6545, 6550]

# Age of Shadow Form at which the glyph for the next one is used
GLYPH_AT = 20.5
FIRST_GLYPH_IN_WING_AT = 19.8

THERE = 250
POINT_LIMIT = 45
HOLD_LIMIT = 90
CALL_EVERY = 1.8
FLAG_EVERY = 8

# Around the bridge of the trolls
BRIDGE_X = (9300, 22000)
BRIDGE_Y = (-6700, -1900)
LOW_HEALTH_AT_BRIDGE = 0.38
HEART_AT_BRIDGE_EVERY = 4.5
# Points of health
LOW_HEALTH = 100


def run(gw):
    gw.travel.leave_outpost(WAY_OUT, VERDANT_CASCADES)
    gw.step(1, 7, "Running to the bridge of the trolls")
    tank = Tank()
    tank.open()
    for _ in range(10):
        # More than once, as the heroes may arrive later than the player
        flag_heroes(HEROES_WAIT)
        gw.sleep_about(0.18)
    tank.follow(TO_THE_BRIDGE)
    gw.step(2, 7, "Getting past the trolls")
    tank.follow(OVER_THE_BRIDGE, among_trolls=True)
    gw.step(3, 7, "Running to Slavers' Exile")
    tank.follow(TO_SLAVERS_EXILE)
    gw.travel.exit_to(SLAVERS_ENTRANCE, SLAVERS_EXILE)
    hold_thommis(tank, first_step=4, steps=7, with_consumables=True)


def hold_thommis(tank, first_step, steps, with_consumables=False):
    gw.step(first_step, steps, "Entering the wing of Justiciar Thommis")
    enter_wing(tank)
    try:
        hold_wing(tank, first_step, steps, with_consumables)
    except gw.Error as error:
        if isinstance(error, gw.Interrupted) or not is_dead():
            raise
        # The original waits for ever then, so that the user can take over
        reason = "the player died in the wing of Justiciar Thommis. From the shrine, the variant Thommis goes on"
        raise gw.Refused(reason) from None


def enter_wing(tank):
    if gw.map.is_on(WING):
        return
    problem = None
    for _ in range(WING_TRIES):
        tank.follow(TO_THE_WING, keep_up=False)
        try:
            gw.travel.exit_to(WING_ENTRANCE, WING)
            return
        except gw.Interrupted:
            raise
        except gw.Error as error:
            gw.agents.check_alive()
            problem = error
    raise problem


def hold_wing(tank, first_step, steps, with_consumables):
    tank.go_to(HERO_WALL, keep_up=False)
    flag_heroes(HERO_WALL)
    gw.sleep_about(0.3)
    tank.go_to(BRIDGE, keep_up=False)
    if with_consumables:
        gw.items.use_consumables()

    gw.step(first_step + 1, steps, "Drawing the foes together")
    tank.is_opening = True
    for skill in (GLYPH_OF_SWIFTNESS, SHADOW_FORM, SHROUD_OF_DISTRESS, DWARVEN_STABILITY, DARK_ESCAPE):
        tank.use(skill)
        gw.sleep(0.08)
    tank.is_first_in_wing = True
    tank.dodges = True
    tank.follow(DRAWING)
    tank.is_opening = False
    tank.refresh(GLYPH_OF_SWIFTNESS, SHADOW_FORM, I_AM_UNSTOPPABLE, DARK_ESCAPE)

    gw.step(first_step + 2, steps, "Bringing them to the wall")
    tank.follow(TO_THE_ANCHOR)
    tank.refresh(
        GLYPH_OF_SWIFTNESS, SHADOW_FORM, SHROUD_OF_DISTRESS, DWARVEN_STABILITY, DARK_ESCAPE, I_AM_UNSTOPPABLE
    )
    tank.follow(TO_THE_WALL)
    gw.step(first_step + 3, steps, "Holding them while the heroes kill")
    hold(tank)


def hold(tank):
    tank.repeats_unstoppable = False
    tank.dodges = False
    if not foes_at_wall():
        raise gw.Error("no foes have followed to the wall")
    use_frozen_soil()
    soil_at = gw.now()
    called_at = flagged_at = -math.inf
    until = gw.now() + HOLD_LIMIT
    while gw.now() < until:
        gw.agents.check_alive()
        tank.keep_up()
        if gw.now() - flagged_at >= FLAG_EVERY:
            flag_heroes(HERO_WALL)
            flagged_at = gw.now()
        if gw.now() - called_at >= CALL_EVERY:
            target = pick_target()
            if target is not None:
                gw.agents.call_target(target)
            called_at = gw.now()
        if gw.now() - soil_at >= FROZEN_SOIL_EVERY and use_frozen_soil():
            soil_at = gw.now()
        if not foes_at_wall():
            gw.agents.check_alive()
            return
        gw.sleep(0.18)
    gw.agents.check_alive()
    gw.warn("The time for holding the foes is over, and some still live")


def foes_at_wall():
    return gw.agents.foes_in_range(1400, HERO_WALL) + gw.agents.foes_in_range(1200)


def pick_target():
    foes = gw.agents.foes()
    for model in MONKS:
        for foe in foes:
            if foe.model == model:
                return foe
    return next(iter(foes), None)


def use_frozen_soil():
    """So that the monks cannot revive the others. Only with a full team, as in the original."""
    heroes = gw.party.heroes()
    if len(heroes) < 7:
        return False
    for hero in heroes:
        if hero.name == "Xandra" and gw.skills.is_recharged(FROZEN_SOIL, hero.number):
            gw.skills.start_hero_skill(hero.number, FROZEN_SOIL)
            return True
    return False


def flag_heroes(at):
    for hero in gw.party.heroes():
        gw.party.flag_hero(hero.number, at)


def is_dead():
    me = gw.agents.player()
    return me.is_dead or me.health <= 0


class Tank:
    """Keeps the enchantments and stances up while it runs, and gets free when something is in the way."""

    def __init__(self):
        self.shadow_form_at = -math.inf
        # The glyph was used, so Shadow Form comes next and nothing else
        self.has_glyph = False
        self.escapes = 0
        self.repeats_unstoppable = False
        self.is_opening = False
        self.is_first_in_wing = False
        self.dodges = False
        # Where it goes now
        self.to = None

        self.heart_at = -math.inf
        self.hook_at = -math.inf
        self.failed_hooks = 0
        self.pinch_at = -math.inf
        self.arc_at = -math.inf
        self.detour_at = -math.inf

    # Staying alive

    def use(self, skill, target=None):
        """The original counts a skill as used in any case. Here a lost one is tried again."""
        if not gw.skills.is_recharged(skill):
            return False
        if not gw.skills.use_skill(skill, target) and gw.skills.is_recharged(skill):
            return False
        if skill == GLYPH_OF_SWIFTNESS:
            self.has_glyph = True
        elif skill == SHADOW_FORM:
            self.has_glyph = False
            self.shadow_form_at = gw.now()
        elif skill == DARK_ESCAPE:
            self.escapes += 1
        return True

    def refresh(self, *skills):
        for skill in skills:
            gw.agents.check_alive()
            if self.use(skill):
                if skill == I_AM_UNSTOPPABLE:
                    self.repeats_unstoppable = True
                gw.sleep(0.08)

    def open(self):
        for skill in (GLYPH_OF_SWIFTNESS, SHADOW_FORM):
            self.use(skill)
            gw.sleep(0.08)

    def keep_up(self):
        if not self.is_opening and self.use_heart_of_shadow():
            return
        if self.keep_up_shadow_form():
            return
        if not gw.skills.has_effect("SHROUD_OF_DISTRESS") and self.use(SHROUD_OF_DISTRESS):
            gw.sleep(0.05)
            return
        if not gw.skills.has_effect("DARK_ESCAPE") and gw.skills.is_recharged(DARK_ESCAPE):
            # Dwarven Stability lasts for two of them
            if self.escapes % 2 == 1:
                if not self.use(DWARVEN_STABILITY):
                    return
                gw.sleep(1.04)
            self.use(DARK_ESCAPE)
            gw.sleep(0.05)
            return
        if self.repeats_unstoppable or gw.skills.has_effect("CRIPPLED"):
            if self.use(I_AM_UNSTOPPABLE):
                self.repeats_unstoppable = True
                gw.sleep(0.04)

    def keep_up_shadow_form(self):
        """Whether nothing else may be used now."""
        age = gw.now() - self.shadow_form_at
        is_due = age >= (FIRST_GLYPH_IN_WING_AT if self.is_first_in_wing else GLYPH_AT)
        if not self.has_glyph and is_due and self.use(GLYPH_OF_SWIFTNESS):
            gw.sleep(0.08)
        if not self.has_glyph:
            return False
        if not gw.skills.is_recharged(SHADOW_FORM):
            return True
        if self.dodges:
            self.step_aside()
        if self.use(SHADOW_FORM):
            if self.is_first_in_wing:
                self.is_first_in_wing = False
                self.repeats_unstoppable = True
                if self.use(I_AM_UNSTOPPABLE):
                    gw.sleep(0.04)
            gw.sleep(0.06)
        return True

    def step_aside(self):
        """Two small steps to the left, so that arrows miss while the next Shadow Form is cast."""
        me = gw.agents.player()
        if self.to is None or not me.is_moving:
            return
        ahead = math.atan2(self.to[1] - me.position.y, self.to[0] - me.position.x)
        for distance in (120, 240):
            gw.move.start(me.position.towards(ahead + math.pi / 2, distance))
            gw.sleep(0.09)

    def use_heart_of_shadow(self):
        me = gw.agents.player()
        is_low = me.health_points is not None and me.health_points < LOW_HEALTH
        x, y = me.position
        is_low_at_bridge = (
            BRIDGE_X[0] <= x <= BRIDGE_X[1]
            and BRIDGE_Y[0] <= y <= BRIDGE_Y[1]
            and me.health <= LOW_HEALTH_AT_BRIDGE
            and gw.now() - self.heart_at >= HEART_AT_BRIDGE_EVERY
        )
        if not is_low and not is_low_at_bridge:
            return False
        if not self.use(HEART_OF_SHADOW, nearest_foe() or me):
            return False
        self.heart_at = gw.now()
        gw.sleep(0.04)
        return True

    # Walking

    def follow(self, points, **options):
        for point in points:
            self.go_to(point, **options)

    def go_to(self, to, keep_up=True, among_trolls=False):
        self.to = to
        start = progress_at = gw.now()
        last = math.inf
        gw.move.start(to)
        while (distance := gw.agents.player().distance_to(to)) > THERE:
            gw.agents.check_alive()
            if gw.now() - start > POINT_LIMIT:
                raise gw.Error(f"did not get to {to}")
            if keep_up:
                self.keep_up()
            distance = gw.agents.player().distance_to(to)
            if distance < last - 30:
                progress_at = gw.now()
                self.failed_hooks = 0
            last = distance

            stuck_for = gw.now() - progress_at
            if stuck_for > (0.9 if among_trolls else 1.6) and self.hook(to, among_trolls):
                progress_at = gw.now()
                gw.sleep(0.12)
                continue
            if stuck_for > 4.5:
                if among_trolls and gw.now() - start < 9:
                    # Only hooks at first
                    gw.move.start(to)
                    gw.sleep(0.12)
                    continue
                if not self.get_free(to):
                    self.use_what_frees()
                progress_at = gw.now()
            gw.move.start(to)
            gw.sleep(0.22)

    def walk(self, steps):
        for point, pause in steps:
            gw.move.start(point)
            gw.sleep(pause)

    def hook(self, to, among_trolls):
        """To the right, to the left and on, to get around whoever stands in the way. Whether that helped."""
        if gw.now() - self.hook_at < (0.7 if among_trolls else 1.8):
            return False
        me = gw.agents.player().position
        far = me.distance_to(to)
        if far < 1:
            return False
        ahead_x, ahead_y = (to[0] - me.x) / far, (to[1] - me.y) / far
        more = min(self.failed_hooks, 4)
        side = 100 + more * 25 + (40 if among_trolls else 0)
        ahead = 280 + more * 40 + (80 if among_trolls else 0)

        def beside(right, forward):
            return (me.x + ahead_y * right + ahead_x * forward, me.y - ahead_x * right + ahead_y * forward)

        self.hook_at = gw.now()
        points = [beside(side, ahead * 0.35), beside(-side, ahead * 0.75), beside(0, ahead), to]
        self.walk((point, 0.22) for point in points)
        if gw.agents.player().distance_to(me) < 80:
            self.failed_hooks += 1
            return False
        self.failed_hooks = 0
        return True

    def get_free(self, to):
        """Around the trolls on both sides of the bridge, where they like to stand."""
        me = gw.agents.player().position
        now = gw.now()
        if me.distance_to((12650, -5085)) <= 1200 and now - self.pinch_at >= 7:
            self.pinch_at = now
            left = [(12490, -5240), (12597, -5151), (12641, -5099), (12677, -4801), (12771, -4648), (12951, -4422), to]
            self.walk(zip(left, (0.36, 0.34, 0.34, 0.36, 0.36, 0.36, 0.36)))
        elif me.distance_to((12000, -4950)) <= 3000 and now - self.arc_at >= 7:
            self.arc_at = now
            arc = [(-450, -420), (-220, -930), (520, -980), (980, -420), (900, 240)]
            points = [(me.x + x, me.y + y) for x, y in arc] + [to]
            self.walk(zip(points, (0.35, 0.36, 0.36, 0.36, 0.36, 0.36)))
        elif (
            me.distance_to((18850, -3500)) <= 2600
            and 16000 <= me.x <= 20800
            and -5600 <= me.y <= -700
            and now - self.detour_at >= 7
        ):
            # Back first, so that the troll follows, and then past it
            self.detour_at = now
            points = [(17600, -2300), (16800, -1500), (16000, -800), (17650, -1200), (19250, -1900), (20650, -3200)]
            self.walk(zip(points, (0.38, 0.38, 0.42, 0.36, 0.36, 0.42)))
        else:
            return False
        gw.sleep(0.12)
        return True

    def use_what_frees(self):
        self.use(I_AM_UNSTOPPABLE)
        # The original asks for less than 45 of a health between 0 and 1, so it always does this
        foe = nearest_foe()
        if foe is not None:
            self.use(HEART_OF_SHADOW, foe)


def nearest_foe():
    return next(iter(gw.agents.foes()), None)
