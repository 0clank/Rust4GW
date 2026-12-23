"""Defends Zhellix while he performs his ritual at the entrance of the citadel, until all waves are over and he walks on.

Ported from src/farms/Gemstones.au3 of BotsHub, by Crux and Gahais, Copyright 2025 caustic-kronos, Apache License 2.0.
Changed: written in Python for Rust4GW.
"""

import gw
from gw import SPIRIT

ENTRANCE = (6081, -13314)
ENTER = 0x84
CITADEL = "THE_EBONY_CITADEL_OF_MALLYX"

ZHELLIX = 5272
# His agent in a party of 8, if none of his kind is found
ZHELLIX_AGENT = 15
# He walks on after the last wave
RITUAL_RANGE = 1500

SPOT = (-3432, -5564)
SPOT_SIZE = 250
FIGHT_RANGE = 2000
FIGHT_LIMIT = 12.5 * 60
WAVES = 19

BEGIN_LIMIT = 90
FIND_LIMIT = 20

# Energy of the skills from 1 to 8 of the build in the JSON file. The original goes by it for other builds too
ENERGY = [15, 10, 0, 0, 0, 0, 5, 10]


def run(gw):
    gw.travel.enter_mission(ENTRANCE, [ENTER])
    if not gw.map.is_on(CITADEL):
        raise gw.Error("this is not The Ebony Citadel of Mallyx")
    # He begins once somebody comes close
    gw.wait_until("Zhellix", FIND_LIMIT, lambda: find_zhellix() is not None)
    gw.move.approach(find_zhellix(), SPOT_SIZE)
    gw.sleep_about(1)
    go_to_spot()
    gw.party.spread_heroes(SPOT_SIZE + 10)
    gw.items.use_consumables()
    gw.sleep(2)
    Defence().run()


def find_zhellix():
    found = [agent for agent in gw.agents.all() if agent.model == ZHELLIX]
    if found:
        return min(found, key=gw.agents.player().distance_to)
    return gw.agents.agent(ZHELLIX_AGENT)


def is_player_dead():
    return gw.agents.player().is_dead


def is_a_hero_alive():
    heroes = [gw.agents.agent(hero.agent) for hero in gw.party.heroes() if hero.agent is not None]
    return any(hero is not None and not hero.is_dead for hero in heroes)


def check_party():
    # The heroes go on without the player, and may revive it
    if is_player_dead() and not is_a_hero_alive():
        raise gw.Error("the player died, and so did all heroes")


def check_not_lost():
    zhellix = find_zhellix()
    if zhellix is None or zhellix.is_dead:
        raise gw.Error("Zhellix died")
    check_party()


def is_ritual_going_on():
    zhellix = find_zhellix()
    is_near = zhellix is not None and zhellix.distance_to(gw.agents.player()) < RITUAL_RANGE
    return is_near or gw.agents.foes_in_range(FIGHT_RANGE) > 0


def go_to_spot():
    if is_player_dead():
        return
    try:
        gw.move.run_to(SPOT)
    except gw.Error:
        # Dying on the way is no end
        if not is_player_dead():
            raise


class Defence:
    def __init__(self):
        self.waves = 0
        self.is_wave = False
        self.lull_since = None
        self.looked_at_spot = float("-inf")
        self.called = None

    def run(self):
        began = gw.now()
        has_begun = False
        while True:
            check_not_lost()
            foes = gw.agents.foes_in_range(FIGHT_RANGE, SPOT)
            has_begun = has_begun or foes > 0
            if has_begun and not is_ritual_going_on():
                break
            if not has_begun and gw.now() - began > BEGIN_LIMIT:
                raise gw.Error("Zhellix did not begin the ritual: no foes came")
            gw.items.use_consumables()
            gw.sleep(1)
            self.count_waves(foes)
            # Those who came and died since the last look count too
            has_begun = self.kill_foes() or has_begun
            if not is_player_dead():
                gw.items.pick_up_items(SPIRIT)
            go_to_spot()
        check_not_lost()
        gw.info(f"The defence is over after wave {self.waves}")

    def count_waves(self, foes):
        """Only for the log. A few foes often stay far away, so a wave is over once there were at most 2 for 6 seconds."""
        if foes >= 3:
            self.lull_since = None
            if not self.is_wave:
                self.waves += 1
                self.is_wave = True
                gw.step(min(self.waves, WAVES), WAVES, f"Wave {self.waves}")
            return
        if self.lull_since is None:
            self.lull_since = gw.now()
        if gw.now() - self.lull_since >= 6:
            self.is_wave = False

    def kill_foes(self):
        """True if there were some."""
        has_fought = False
        until = gw.now() + FIGHT_LIMIT
        while gw.now() < until:
            check_party()
            # The original only notices it after the fight
            zhellix = find_zhellix()
            if zhellix is not None and zhellix.is_dead:
                raise gw.Error("Zhellix died")
            self.stay_at_spot()
            foes = gw.agents.foes(FIGHT_RANGE)
            if not foes:
                break
            has_fought = True
            if is_player_dead():
                gw.sleep(0.25)
                continue
            foe = foes[0]
            gw.agents.change_target(foe)
            if self.called != foe.id:
                gw.agents.call_target(foe)
                self.called = foe.id
            gw.sleep(0.1)
            use_skills_on(foe, until)
        gw.sleep_about(0.5)
        return has_fought

    def stay_at_spot(self):
        if gw.now() - self.looked_at_spot < 2:
            return
        self.looked_at_spot = gw.now()
        if gw.agents.player().distance_to(SPOT) > SPOT_SIZE:
            go_to_spot()


def use_skills_on(foe, until):
    """Uses the skills in order until the foe is dead, or whatever the game has as target then."""
    slot = 0
    while foe is not None and foe.allegiance == "foe" and not foe.is_dead and gw.now() < until:
        slot = slot % 8 + 1
        gw.agents.attack(foe)
        gw.sleep(0.1)
        if gw.agents.player().energy >= ENERGY[slot - 1] and gw.skills.use_skill(slot, foe):
            gw.sleep(0.1)
        if is_player_dead():
            return
        foe = gw.agents.target()
