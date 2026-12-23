"""Waits in The Shattered Ravines until the spirit slaves have killed their opponents and stand together, and kills them.

Ported from src/farms/SpiritSlaves.au3 of BotsHub, by caustic-kronos, with Gahais, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from gw import SPELLCAST
from shattered_ravines import ROUNDS, Ravines, is_crippled

# The skills of the build in the JSON file
MANTRA_OF_RESOLVE = 1
CHANNELING = 2
GREAT_DWARF_ARMOR = 3
ARCANE_ECHO = 4
VENGEFUL_WAS_KHANHEI = 5
VENGEFUL_WEAPON = 6
I_AM_UNSTOPPABLE = 7
MINDBENDER = 8
# ID_VENGEFUL_WAS_KHANHEI in GWA2_ID_Skills.au3
VENGEFUL_WAS_KHANHEI_ID = 790
# The original has no limit for a fight
FIGHT_LIMIT = 5 * 60


def run(gw):
    gw.step(1, ROUNDS + 1, "Running to The Shattered Ravines")
    ravines = Ravines(kill_group, kill_at_once, hurry)
    ravines.run_there()
    ravines.play_rounds()


def hurry():
    gw.skills.use_skill(MINDBENDER)


def kill_group(target):
    hurry()
    gw.move.approach(target)

    # Spirits nearby can make skills cost more
    for _ in range(10):
        if energy() >= 40:
            break
        gw.sleep(3)
        gw.agents.check_alive()
    gw.skills.use_skill(MANTRA_OF_RESOLVE)
    # The pauses are for energy
    gw.sleep_about(6)
    fight = Fight(can_always_use_weapon=True)
    fight.use_now(CHANNELING)
    gw.sleep_about(1.5)
    fight.use_now(GREAT_DWARF_ARMOR)
    gw.skills.use_skill(ARCANE_ECHO)

    target = gw.agents.agent(target) or target
    gw.move.start(target)
    gw.sleep_about(1)
    fight.use_now(VENGEFUL_WAS_KHANHEI)
    fight.kill()


def kill_at_once():
    """For foes that have noticed the player too early."""
    gw.move.run_to((-7475, -8040))
    gw.skills.use_skill(MANTRA_OF_RESOLVE)
    gw.sleep(0.05)
    fight = Fight(can_always_use_weapon=False)
    fight.use_now(CHANNELING)
    gw.sleep(0.05)
    fight.use_now(GREAT_DWARF_ARMOR)
    gw.skills.use_skill(ARCANE_ECHO)
    gw.sleep(0.05)
    fight.use_now(VENGEFUL_WAS_KHANHEI)
    fight.kill()


def energy():
    return gw.agents.player().energy


class Fight:
    def __init__(self, can_always_use_weapon):
        self.can_always_use_weapon = can_always_use_weapon
        # When a skill was used last
        self.used = {}

    def use_now(self, skill):
        gw.skills.use_skill(skill)
        # Also if it failed, as in the original
        self.used[skill] = gw.now()

    def since(self, skill):
        return gw.now() - self.used[skill]

    def kill(self):
        """The foes die of their own attacks, as long as the skills are kept up."""
        until = gw.now() + FIGHT_LIMIT
        while count := gw.agents.foes_in_range(SPELLCAST + 200):
            gw.agents.check_alive()
            if gw.now() > until:
                raise gw.Error("the slaves did not die")
            self.use_skills(count)
            gw.sleep(0.25)
        gw.agents.check_alive()
        if is_crippled():
            gw.skills.use_skill(I_AM_UNSTOPPABLE)
        gw.skills.use_skill(MINDBENDER)
        gw.items.pick_up_items()

    def use_skills(self, count):
        if self.since(VENGEFUL_WAS_KHANHEI) > 9:
            echo = gw.skills.skillbar()[ARCANE_ECHO - 1]
            if echo.is_recharged and echo.skill == VENGEFUL_WAS_KHANHEI_ID:
                gw.skills.use_skill(ARCANE_ECHO)
                self.used[VENGEFUL_WAS_KHANHEI] = gw.now()
            elif gw.skills.is_recharged(VENGEFUL_WAS_KHANHEI):
                self.use_now(VENGEFUL_WAS_KHANHEI)
        if self.can_always_use_weapon or count < 5:
            if energy() >= 15 and gw.skills.is_recharged(VENGEFUL_WEAPON):
                gw.skills.use_skill(VENGEFUL_WEAPON)
        # Not worth it against a few
        if count > 3 and self.since(CHANNELING) > 44:
            self.use_now(CHANNELING)
        if count > 3 and self.since(GREAT_DWARF_ARMOR) > 38:
            self.use_now(GREAT_DWARF_ARMOR)
