"""Kills the undead at the entrance of the Cathedral of Flames with a scythe, as a dervish or as an assassin.

Ported from src/farms/CoF.au3 of BotsHub, by DeeperBlue and unknown, with Gahais, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW, without the log for finding mistakes.
"""

import gw
from gw import COMPASS, EARSHOT

QUEST = "TEMPLE_OF_THE_DAMNED"
GRON = (-19166, 17980)
ASK_FOR_QUEST = 0x832103
ENTER = [0x832105, 0x88]
WAY_BACK = (-19300, -8250)
# From this far away it pays to begin beside Gron the next time. The original does so in its first run
FAR_AWAY = 1500

# Murakai's Servant, Crypt Ghoul, Slasher, Wraith and Banshee, Shock Phantom, Ash Phantom
UNDEAD = (7069, 7075, 7077, 7079, 7081, 7083, 7085)
# MOB_AGGRO_RANGE in Utils.au3
AGGRO = EARSHOT + 10

BEFORE_THE_FIGHT = (-16850, -8930)
FIGHT = (-15220, -8950)
# Without this much adrenaline these two skills are not tried
CRIPPLING_VICTORY_ADRENALINE = 150
REAP_IMPURITIES_ADRENALINE = 120
# For the dervish the original has no limit
FIGHT_LIMIT = 10 * 60


def run(gw):
    gw.sleep(10)
    gw.step(1, 4, "Entering the Cathedral of Flames")
    is_far = gw.agents.player().distance_to(GRON) > FAR_AWAY
    enter()
    if is_far:
        gw.info("Going back once, so that the next runs begin beside Gron")
        gw.sleep_about(2.5)
        gw.travel.exit_to(WAY_BACK, "DOOMLORE_SHRINE")
        enter()

    gw.npc.talk((-18250, -8595), dialogs=[0x84])
    is_assassin = gw.agents.player().profession == "assassin"
    farmer = Assassin() if is_assassin else Dervish()
    gw.step(2, 4, "Getting ready")
    farmer.prepare()
    gw.step(3, 4, "Killing the undead")
    kill_undead(farmer)
    gw.step(4, 4, "Picking up loot")
    gw.items.pick_up_items()


def enter():
    if not gw.quests.is_in_log(QUEST):
        gw.npc.talk(GRON, dialogs=[ASK_FOR_QUEST])
        gw.quests.take(QUEST)
        gw.sleep(1)
    gw.travel.enter_mission(GRON, ENTER)
    gw.map.wait_for_map("CATHEDRAL_OF_FLAMES")


def nearest_undead():
    undead = (foe for foe in gw.agents.foes(COMPASS) if foe.model in UNDEAD)
    return next(undead, None)


def kill_undead(farmer):
    target = nearest_undead()
    if target is None:
        raise gw.Error("there are no undead")
    farmer.keep_up()
    until = gw.now() + FIGHT_LIMIT
    # The two attacks in turns
    is_crippling_next = True
    while target is not None and target.distance_to(gw.agents.player()) < AGGRO:
        if gw.now() > until:
            gw.warn("Some undead still live, but the time is over")
            break
        skills = gw.skills.skillbar()
        if is_crippling_next and skills[farmer.CRIPPLING_VICTORY - 1].adrenaline >= CRIPPLING_VICTORY_ADRENALINE:
            gw.skills.use_skill(farmer.CRIPPLING_VICTORY, target)
            is_crippling_next = False
        elif not is_crippling_next and skills[farmer.REAP_IMPURITIES - 1].adrenaline >= REAP_IMPURITIES_ADRENALINE:
            gw.skills.use_skill(farmer.REAP_IMPURITIES, target)
            is_crippling_next = True
        else:
            gw.agents.attack(target)
            gw.sleep(0.2)
        farmer.keep_up()
        gw.sleep(0.1)
        gw.agents.check_alive()
        target = nearest_undead()
    gw.sleep_about(0.2)
    gw.agents.check_alive()


class Dervish:
    PIOUS_FURY = 1
    GRENTHS_AURA = 2
    VOW_OF_SILENCE = 3
    SIGNET_OF_MYSTIC_SPEED = 4
    CRIPPLING_VICTORY = 5
    REAP_IMPURITIES = 6
    VOW_OF_PIETY = 7
    I_AM_UNSTOPPABLE = 8

    def __init__(self):
        self.silent_since = float("-inf")

    def prepare(self):
        gw.move.run_to(BEFORE_THE_FIGHT)
        gw.skills.use_skill(self.VOW_OF_PIETY)
        self.renew()
        gw.skills.use_skill(self.SIGNET_OF_MYSTIC_SPEED)
        gw.move.run_to(FIGHT)
        gw.skills.use_skill(self.I_AM_UNSTOPPABLE)
        gw.sleep(0.5)

    def renew(self):
        # First, as spells do not work under Vow of Silence
        gw.skills.force_skill(self.GRENTHS_AURA)
        gw.skills.use_skill(self.VOW_OF_SILENCE)
        self.silent_since = gw.now()

    def keep_up(self):
        if gw.now() - self.silent_since >= 10:
            gw.skills.use_skill(self.PIOUS_FURY)
            self.renew()


class Assassin:
    DEADLY_PARADOX = 1
    SHADOW_FORM = 2
    SHROUD_OF_DISTRESS = 3
    CRIPPLING_VICTORY = 4
    REAP_IMPURITIES = 5
    GRENTHS_AURA = 6
    CRITICAL_AGILITY = 7
    SIGNET_OF_MYSTIC_SPEED = 8

    def __init__(self):
        self.shadow_form_at = float("-inf")

    def prepare(self):
        gw.move.run_to(BEFORE_THE_FIGHT)
        self.use_shadow_form()
        for skill in (self.SHROUD_OF_DISTRESS, self.CRITICAL_AGILITY, self.SIGNET_OF_MYSTIC_SPEED):
            gw.skills.use_skill(skill)
            gw.sleep_about(0.08)
        gw.move.run_to(FIGHT)
        gw.sleep(0.5)

    def use_shadow_form(self):
        gw.skills.use_skill(self.DEADLY_PARADOX)
        gw.sleep(0.5)
        gw.skills.use_skill(self.SHADOW_FORM)

    def keep_up(self):
        ready = gw.skills.is_recharged
        if ready(self.SHADOW_FORM) and gw.agents.player().energy >= 20 and gw.now() - self.shadow_form_at > 1.5:
            # Nothing else until both are ready
            if ready(self.DEADLY_PARADOX):
                self.shadow_form_at = gw.now()
                self.use_shadow_form()
            return
        if ready(self.SHROUD_OF_DISTRESS) and gw.skills.effect_time_left("SHROUD_OF_DISTRESS") <= 2.5:
            gw.skills.use_skill(self.SHROUD_OF_DISTRESS)
        if (
            ready(self.CRITICAL_AGILITY)
            and gw.agents.player().energy > 12
            and gw.skills.effect_time_left("CRITICAL_AGILITY") <= 0.5
        ):
            gw.skills.use_skill(self.CRITICAL_AGILITY)
        me = gw.agents.player()
        if ready(self.GRENTHS_AURA) and me.energy > 24 and me.health < 0.9:
            gw.skills.use_skill(self.GRENTHS_AURA)
