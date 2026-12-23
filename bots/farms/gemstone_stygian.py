"""Gathers the stygians of the Stygian Veil in one place, and kills them with Wastrel's Demise or with traps.

Ported from src/farms/GemstoneStygian.au3 of BotsHub, by TonReuf and Gahais, Apache License 2.0. Changed: written in Python for
Rust4GW.
"""

import gw
from gate_of_anguish import go_out, take_blessing

WAY_OUT = [(6798, -15867), (1315, -17924), (-785, -18969), (-1100, -20000)]
ARRIVAL = (-364, -10445)
BLESSING = (7309, -8902)
QUEST_GIVER = (7188, -9108)
QUEST = "BREACHING_THE_STYGIAN_VEIL"

# The skills of the assassin and the mesmer in the JSON file
DEADLY_PARADOX = 1
SHADOW_FORM = 2
WASTRELS_DEMISE = 3
MINDBENDER = 4
CHANNELING = 5
DWARVEN_STABILITY = 6
SHADOW_OF_HASTE = 7
DASH = 8

# Those of the ranger
DUST_TRAP = 1
SPIKE_TRAP = 2
FLAME_TRAP = 3
MARK_OF_PAIN = 4
EBON_STANDARD = 5
TRAPPERS_SPEED = 6
WINNOWING = 7
MUDDY_TERRAIN = 8

HERO = 1
SUCCOR = 1
EDGE_OF_EXTINCTION = 2
LACERATE = 3
BRAMBLES = 4

HIDING_SPOT = (10871, -7842)
KILLING_SPOT = (13082, -9788)
TRAP_SPOT = (8177, -11171)
SHORT = 800
LONG = 1300
POINT_LIMIT = 180


def run(gw):
    is_ranger = gw.agents.player().profession == "ranger"
    farmer = Trapper() if is_ranger else Tank()
    gw.step(1, 3, "Taking the quest")
    go_out(WAY_OUT, ARRIVAL, "Stygian Veil")
    farmer.run_to((2415, -10451))
    gw.sleep_about(15)
    farmer.run_to((7010, -9050))
    gw.sleep_about(0.25)
    gw.agents.check_alive()
    take_blessing(BLESSING)
    if gw.quests.is_in_log(QUEST):
        raise gw.Error("the quest Breaching the Stygian Veil is in the log already, so no stygians come")
    gw.npc.talk(QUEST_GIVER)
    gw.quests.take(QUEST)
    farmer.farm()


class Farmer:
    def keep_running(self):
        pass

    def run_to(self, point):
        # The original goes on where it gets stuck
        gw.move.run_through(point, self.keep_running, timeout=POINT_LIMIT, spread=20)

    def hide(self, meanwhile=lambda: None):
        """Waits where the stygians run past."""
        gw.agents.check_alive()
        self.run_to((10575, -8170))
        gw.move.run_to(HIDING_SPOT, 0)
        gw.sleep_about(7.5)
        meanwhile()
        gw.sleep_about(7.5)
        self.run_to((10575, -8170))
        gw.agents.check_alive()


class Tank(Farmer):
    """An assassin or a mesmer under Shadow Form."""

    def keep_running(self):
        for skill in (DWARVEN_STABILITY, DASH):
            if gw.agents.player().energy > 5:
                gw.skills.use_skill(skill)

    def renew_shadow_form(self):
        ready = gw.skills.is_recharged
        if ready(DEADLY_PARADOX) and ready(SHADOW_FORM) and gw.agents.player().energy >= 20:
            gw.skills.use_skill(DEADLY_PARADOX)
            gw.skills.use_skill(SHADOW_FORM)

    def farm(self):
        gw.step(2, 3, "First stygians")
        self.hide()
        self.run_to((12853, -9936))
        if not self.gather_and_kill():
            raise gw.Error("no stygians have followed the player")
        self.run_to((13240, -10006))
        gw.step(3, 3, "Second stygians")
        self.hide()
        self.run_to((12853, -9936))
        self.pick_up()
        if not self.gather_and_kill():
            gw.warn("No more stygians have followed the player")
        gw.move.run_to((13240, -10006))
        # Those that are left are too hard, so it hides from them and comes back for the loot
        self.hide()
        self.run_to((12853, -9936))
        self.pick_up()
        gw.agents.check_alive()

    def pick_up(self):
        gw.items.pick_up_items(LONG, self.renew_shadow_form)

    def gather_and_kill(self):
        """False if none came."""
        gw.move.run_to((13128, -10084))
        gw.move.run_to(KILLING_SPOT, 0)
        gw.sleep_about(0.5)
        gw.skills.use_skill(DWARVEN_STABILITY)
        gw.sleep_about(0.1)
        gw.skills.use_skill(SHADOW_OF_HASTE)
        gw.move.run_to((13240, -10006))
        gw.move.run_to((9437, -9283))
        gw.skills.use_skill(MINDBENDER)
        # Here they notice the player
        gw.move.run_to((8567, -9050))
        gw.sleep_about(0.2)
        gw.move.run_to((12376, -9557))
        gw.sleep_about(1.5)
        # Ends Shadow of Haste, which brings the player back to where it was used
        gw.skills.use_skill(DASH)
        gw.sleep(12.5)
        gw.agents.check_alive()
        if gw.agents.foes_in_range(LONG) == 0:
            return False
        # `max_duration` ends this, as in the original
        while gw.agents.foes_in_range(LONG) > 0:
            self.fight()
            gw.sleep_about(0.1)
            gw.agents.check_alive()
        return True

    def fight(self):
        self.renew_shadow_form()
        foe = next(iter(gw.agents.foes()), None)
        if foe is None:
            return
        gw.agents.change_target(foe)
        ready = gw.skills.is_recharged
        # Never when Shadow Form is due
        if ready(CHANNELING) and not ready(SHADOW_FORM) and gw.agents.player().energy > 5:
            gw.skills.use_skill(CHANNELING)
            gw.sleep_about(0.1)
        me = gw.agents.player()
        if (
            not foe.is_hexed
            and ready(WASTRELS_DEMISE)
            and not ready(SHADOW_FORM)
            and me.energy > 5
            and me.distance_to(foe) < SHORT
        ):
            gw.skills.use_skill(WASTRELS_DEMISE, foe)
            gw.sleep_about(0.1)


class Trapper(Farmer):
    """A ranger with traps, and another one as hero for the spirits."""

    def farm(self):
        gw.step(2, 3, "First stygians")
        self.hide(self.succor)
        self.trap_and_kill()
        gw.party.call_all_back()
        gw.move.run_to((9900, -5200))
        gw.agents.check_alive()
        gw.sleep_about(7.5)
        self.succor()
        gw.sleep_about(7.5)
        gw.step(3, 3, "Second stygians")
        self.trap_and_kill()

    def succor(self):
        gw.skills.start_hero_skill(HERO, SUCCOR, gw.agents.player())

    def trap_and_kill(self):
        gw.agents.check_alive()
        gw.party.flag_party((9300, -9350))
        for point in [(10844, -10205), (10313, -11156), (8269, -11160)]:
            gw.move.run_to(point)
        gw.move.run_to(TRAP_SPOT, 0)

        gw.skills.start_hero_skill(HERO, EDGE_OF_EXTINCTION)
        gw.skills.use_skill(WINNOWING)
        gw.skills.use_skill(MUDDY_TERRAIN)
        gw.skills.start_hero_skill(HERO, LACERATE)
        # Traps stay for 90 seconds, so this lays as many as there can be
        for _ in range(3):
            self.lay_traps()
        gw.skills.start_hero_skill(HERO, BRAMBLES)

        foe = next(iter(gw.agents.foes()), None)
        if foe is None:
            raise gw.Error("there are no stygians")
        gw.move.approach(foe)
        gw.skills.use_skill(MARK_OF_PAIN, foe)
        gw.move.run_to((8368, -11244))
        gw.skills.use_skill(EBON_STANDARD)
        # `max_duration` ends this, as in the original
        while gw.agents.foes_in_range(LONG) > 0:
            gw.agents.check_alive()
            gw.sleep_about(0.25)
        gw.sleep_about(0.25)
        gw.agents.check_alive()
        gw.items.pick_up_items(LONG)

    def lay_traps(self):
        gw.skills.use_skill(TRAPPERS_SPEED)
        until = gw.now() + 23
        while gw.now() < until:
            gw.agents.check_alive()
            trap = next((trap for trap in (DUST_TRAP, SPIKE_TRAP, FLAME_TRAP) if gw.skills.is_recharged(trap)), None)
            if trap is not None:
                gw.skills.use_skill(trap)
            gw.sleep(0.1)
