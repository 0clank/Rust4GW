"""Pulls three groups of mantids together in Wajjun Bazaar under Shadow Form, and kills them with Whirling Defense.

Ported from src/farms/Mantids.au3 of BotsHub, by caustic-kronos and Gahais, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import AREA, EARSHOT, NEARBY

WAY_OUT = [(-22000, 12500), (-21750, 14500)]
WAY_BACK = [(9100, -19600), (9100, -20500)]

# The skills of the build in the JSON file
SERPENTS_QUICKNESS = 1
SHADOW_FORM = 2
SHROUD_OF_DISTRESS = 3
LIGHTNING_REFLEXES = 4
WAY_OF_PERFECTION = 5
DEATHS_CHARGE = 6
WHIRLING_DEFENSE = 7
EDGE_OF_EXTINCTION = 8

HERO = 1
VOCAL_WAS_SOGOLON = 1
INCOMING = 2
FALL_BACK = 3
BRACE_YOURSELF = 4
ENDURING_HARMONY = 5
THEYRE_ON_FIRE = 6
MAKE_HASTE = 7
BLADETURN_REFRAIN = 8

# Where a group stands, and where to go once it has noticed the player
GROUPS = [
    ((700, -16700), (-800, -15800)),
    ((-1350, -16250), (-700, -14800)),
    ((-1600, -14500), (0, -14300)),
]

# The original has no limit for the wait
SHADOW_FORM_LIMIT = 60


def run(gw):
    gw.travel.leave_outpost(WAY_OUT, "WAJJUN_BAZAAR", WAY_BACK)
    gw.step(1, 4, "Running there")
    run_there()
    gw.step(2, 4, "Pulling three groups")
    pull_groups()
    gw.step(3, 4, "Killing the mantids")
    kill()
    gw.step(4, 4, "Picking up loot")
    pick_up_loot()
    gw.items.open_chests()


def run_there():
    gw.skills.start_hero_skill(HERO, VOCAL_WAS_SOGOLON)
    gw.sleep_about(1.5)
    gw.skills.start_hero_skill(HERO, INCOMING)
    fall_back = Later(8, lambda: gw.skills.start_hero_skill(HERO, FALL_BACK))

    gw.move.run_to((3150, -16350), 0, fall_back.look)
    fall_back.sleep(1.5)
    me = gw.agents.player()
    gw.skills.start_hero_skill(HERO, ENDURING_HARMONY, me)
    fall_back.sleep(1.5)
    gw.skills.start_hero_skill(HERO, THEYRE_ON_FIRE)
    gw.skills.start_hero_skill(HERO, MAKE_HASTE, me)
    use(SERPENTS_QUICKNESS)
    gw.skills.start_hero_skill(HERO, BLADETURN_REFRAIN, me)
    use(SHROUD_OF_DISTRESS)
    gw.skills.use_skill(SHADOW_FORM)
    gw.skills.start_hero_skill(HERO, BRACE_YOURSELF, me)
    gw.sleep(0.05)
    fall_back.look()
    gw.party.flag_party((9000, -19500))


def pull_groups():
    for at, then_to in GROUPS:
        # Of the foes there, the one nearest to the player
        foes = gw.agents.foes(EARSHOT, at)
        target = min(foes, key=gw.agents.player().distance_to, default=None)
        if target is None:
            raise gw.Error(f"there are no mantids near {at}")
        gw.move.aggro(target)
        gw.move.run_to(then_to)

    # Where the monks come close too
    gw.move.run_to((1050, -14950), 0)
    gw.wait_until("Shadow Form", SHADOW_FORM_LIMIT, lambda: gw.skills.is_recharged(SHADOW_FORM), 0.5, alive=True)
    use(SHADOW_FORM)
    use(LIGHTNING_REFLEXES)
    gw.skills.use_skill(WAY_OF_PERFECTION)
    gw.sleep_about(2)
    gw.agents.check_alive()


def kill():
    # Those that did not follow come together too
    foes = gw.agents.foes(around=(-450, -14400))
    if foes:
        gw.skills.force_skill(DEATHS_CHARGE, foes[0])
        gw.sleep_about(0.2)
    gw.move.run_to((-230, -14100))
    gw.move.run_to((-800, -14750))
    gw.sleep_about(1.5)

    gw.move.run_to((-230, -14100))
    middle = gw.agents.middle_of_foes((-250, -14250), AREA)
    if middle is None:
        raise gw.Error("no mantids are left to kill")
    gw.move.run_to(middle)
    gw.skills.force_skill(WHIRLING_DEFENSE)
    gw.sleep(1.5)
    gw.skills.use_skill(EDGE_OF_EXTINCTION)
    for _ in range(3):
        if gw.agents.foes_in_range(NEARBY) == 0:
            break
        gw.sleep_about(1)
    gw.sleep_about(1)
    gw.agents.check_alive()


def pick_up_loot():
    # It can lie too far away, so go to what is left and look again
    for _ in range(8):
        gw.items.pick_up_items()
        gw.agents.check_alive()
        left = gw.items.on_ground()
        if not left:
            return
        gw.move.run_to(left[0], 150)


def use(skill):
    gw.skills.use_skill(skill)
    gw.sleep(0.05)


class Later:
    """Does something once, some seconds from now, whatever else goes on. Somebody has to look at it."""

    def __init__(self, seconds, action):
        self.due = gw.now() + seconds
        self.action = action

    def look(self):
        if self.action is not None and gw.now() >= self.due:
            action, self.action = self.action, None
            action()

    def sleep(self, seconds):
        gw.sleep_about(seconds)
        self.look()
