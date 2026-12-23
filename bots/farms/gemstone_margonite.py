"""Gathers the Margonites of the City of Torc'qua in one crowd, and kills them in the middle of it. A monk hero keeps up five
enchantments on the player.

Ported from src/farms/GemstoneMargonite.au3 of BotsHub, by TonReuf and Gahais, Apache License 2.0. Changed: written in Python for
Rust4GW.
"""

import gw
from gate_of_anguish import go_out, take_blessing
from gw import ADJACENT, EARSHOT

WAY_OUT = [(6816, -13634), (8258, -10419), (10180, -10714), (11250, -11350)]
ARRIVAL = (-18575, -8833)
BLESSING = (-17623, -9670)
QUEST_GIVER = (-17710, -8811)
QUEST = "THE_CITY_OF_TORC_QA"

# The skills of the builds in the JSON file. The assassin has some of them in other places
DEADLY_PARADOX = 1
SHADOW_FORM = 2
SHROUD_OF_DISTRESS = 3
ASSASSIN_GREAT_DWARF_ARMOR = 4
ASSASSIN_SYMPATHETIC_VISAGE = 7
MESMER_WAY_OF_PERFECTION = 4
MESMER_LIGHTBRINGERS_GAZE = 8
RANGER_UNSEEN_FURY = 4
RANGER_DWARVEN_STABILITY = 7
RANGER_WHIRLING_DEFENSE = 8
GLYPH_OF_SWIFTNESS = 1
OBSIDIAN_FLESH = 2
STONEFLESH_AURA = 3
ELEMENTAL_LORD = 4
AURA_OF_RESTORATION = 5
ELEMENTALIST_SYMPATHETIC_VISAGE = 8

MONK = 1
BALTHAZARS_SPIRIT = 1
WATCHFUL_SPIRIT = 2
LIFE_BARRIER = 3
LIFE_BOND = 4
VITAL_BLESSING = 5
BLESSED_SIGNET = 6
EDGE_OF_EXTINCTION = 7
TROLL_UNGUENT = 8

# Around the crowd, and not through it
WAY_OF_MONK = [
    (-15169, -11725),
    (-15129, -12073),
    (-14899, -12458),
    (-14728, -12619),
    (-14351, -12864),
    (-14119, -12864),
    (-13554, -12977),
    (-13327, -12933),
]
MONK_SPOT = (-13181, -12750)

# GWA2_ID.au3: Anur Kaya, Dabi, Su and Ki
CASTERS = (5217, 5218, 5219, 5220)

KILL_RANGE = 800
KILL_LIMIT = 100
POINT_LIMIT = 100
# The original has no limit for this
ENERGY_LIMIT = 30


def run(gw):
    farmer = Farmer()
    gw.step(1, 4, "Enchantments and the quest")
    go_out(WAY_OUT, ARRIVAL, "the City of Torc'qua")
    gw.party.flag_party((-18571, -9328))
    gw.sleep_about(2)
    cast_bonds()
    take_blessing(BLESSING)
    if gw.quests.is_in_log(QUEST):
        raise gw.Error("the quest The City of Torc'qua is in the log already, so it cannot be taken")
    gw.npc.talk(QUEST_GIVER)
    gw.quests.take(QUEST)

    gw.step(2, 4, "Gathering the Margonites")
    gw.move.run_to((-17541, -9431))
    gather(farmer)
    gw.step(3, 4, "Killing them")
    jump_into_crowd(farmer)
    farmer.kill()
    gw.agents.check_alive()
    gw.sleep_about(1)
    gw.step(4, 4, "Picking up loot")
    gw.items.pick_up_items(while_walking=farmer.keep_up)


def monk():
    agents = [hero.agent for hero in gw.party.heroes() if hero.agent is not None]
    return gw.agents.agent(agents[0]) if agents else None


def is_monk_dead():
    hero = monk()
    return hero is not None and hero.is_dead


def cast_bonds():
    """The pauses are for the energy of the monk, and until Blessed Signet is recharged."""
    me = gw.agents.player()
    gw.party.switch_skills(MONK, [BLESSED_SIGNET], False)
    gw.skills.use_hero_skill(MONK, BALTHAZARS_SPIRIT, me)
    rest(10)
    for bond, pause in [(WATCHFUL_SPIRIT, 12), (LIFE_BARRIER, 15), (LIFE_BOND, 10), (VITAL_BLESSING, 10)]:
        gw.skills.use_hero_skill(MONK, bond, me)
        gw.skills.use_hero_skill(MONK, BLESSED_SIGNET)
        rest(pause)
    gw.skills.use_hero_skill(MONK, BALTHAZARS_SPIRIT)
    gw.skills.use_hero_skill(MONK, BLESSED_SIGNET)
    gw.party.switch_skills(MONK, [BLESSED_SIGNET, TROLL_UNGUENT], True)


def rest(seconds):
    until = gw.now() + seconds
    while gw.now() < until:
        gw.agents.check_alive()
        gw.sleep(0.5)


def gather(farmer):
    # Those who fight hand in hand stay close, and the casters come together behind
    farmer.run_to((-13935, -9850))
    gw.party.flag_party((-16878, -9571))
    farmer.run_to((-14321, -11803))
    farmer.run_to((-12115, -11057))
    gw.party.flag_party((-14879, -11729))
    farmer.stand(7)
    # Further away, those at the back would turn to the monk
    farmer.run_to((-10277, -10778))
    for point in WAY_OF_MONK:
        gw.party.flag_party(point)
        farmer.stand(1.5)
    gw.party.flag_party(MONK_SPOT)
    # Until the group far away has come
    farmer.stand(50)
    # Back along the wall, where they follow better
    farmer.run_to((-12065, -10905))
    farmer.stand(5)
    farmer.run_to((-12246, -10149))
    farmer.stand(7)
    farmer.run_to((-12303, -10349))
    if is_monk_dead():
        raise gw.Error("the monk hero died")


def jump_into_crowd(farmer):
    casters = [foe for foe in gw.agents.foes() if foe.model in CASTERS]
    if casters:
        # Their middle. At the edge the others would lose the player
        near = [foe.position for foe in casters if foe.distance_to(casters[0]) <= EARSHOT]
        middle = (sum(at.x for at in near) / len(near), sum(at.y for at in near) / len(near))
        target = next(iter(gw.agents.foes(around=middle)), casters[0])
    else:
        target = next(iter(gw.agents.foes()), None)
    if target is None:
        raise gw.Error("no Margonites have followed the player")

    until = gw.now() + 15
    while gw.agents.player().energy < int(gw.agents.player().max_energy * 0.75) and gw.now() < until:
        gw.agents.check_alive()
        farmer.survive()
        gw.sleep_about(0.25)
    gw.agents.check_alive()
    if not farmer.is_elementalist and gw.skills.use_skill(farmer.deaths_charge, target):
        gw.sleep_about(0.05)
    gw.move.run_to(target, while_running=farmer.survive)


def energy():
    return gw.agents.player().energy


class Farmer:
    """Keeps the player and the monk alive, and kills."""

    def __init__(self):
        self.profession = gw.agents.player().profession
        self.is_elementalist = self.profession == "elementalist"
        is_assassin = self.profession == "assassin"
        self.deaths_charge = 8 if is_assassin else 5
        self.i_am_unstoppable = 5 if is_assassin else 6
        self.ancestors_visage = 6 if is_assassin else 7
        # When a skill was used last
        self.used = {}

    def since(self, skill):
        return gw.now() - self.used.get(skill, float("-inf"))

    def run_to(self, point):
        has_charge = self.profession in ("assassin", "mesmer")
        charge = self.deaths_charge if has_charge else None
        if not gw.move.run_through(point, self.survive, timeout=POINT_LIMIT, spread=25, charge_with=charge):
            raise gw.Error(f"did not get to {point}: the Margonites are all around")

    def stand(self, seconds):
        until = gw.now() + seconds
        while gw.now() < until:
            gw.agents.check_alive()
            self.survive()
            gw.sleep_about(0.05)

    def survive(self):
        self.keep_up()
        self.help_monk()

    def help_monk(self):
        hero = monk()
        if hero is None or hero.is_dead:
            return
        if hero.energy > 10 and hero.health < 0.999 and not gw.skills.has_effect("TROLL_UNGUENT", MONK):
            if gw.skills.is_recharged(TROLL_UNGUENT, MONK):
                gw.skills.start_hero_skill(MONK, TROLL_UNGUENT)
        # It comes to the player before a Margonite has reached it, so that this one turns to the player again
        foe = next(iter(gw.agents.foes(around=hero)), None)
        if foe is not None and (foe.distance_to(hero) < 1200 or hero.health < 0.85):
            gw.party.flag_hero(MONK, gw.agents.player())

    def keep_up(self):
        """Renews what protects the player. The spirits of the Margonites make skills recharge faster and cost more."""
        gw.agents.check_alive()
        if self.is_elementalist:
            self.keep_up_obsidian_flesh()
        else:
            self.keep_up_shadow_form()
        if energy() > 8:
            gw.skills.use_skill(self.i_am_unstoppable)
        gw.agents.check_alive()

    def keep_up_shadow_form(self):
        ready = gw.skills.is_recharged
        if ready(SHADOW_FORM):
            wait_for_energy(33, 4)
            gw.skills.use_skill(DEADLY_PARADOX)
            for _ in range(4):
                if gw.skills.use_skill(SHADOW_FORM):
                    break
                gw.agents.check_alive()
                gw.sleep_about(0.2)
        # Nothing else while Shadow Form is due
        if ready(SHADOW_FORM):
            return
        if energy() > 14:
            gw.skills.use_skill(SHROUD_OF_DISTRESS)
        if self.profession == "assassin":
            if energy() > 8 and not gw.skills.has_effect("GREAT_DWARF_ARMOR"):
                gw.skills.use_skill(ASSASSIN_GREAT_DWARF_ARMOR)
        elif self.profession == "mesmer":
            if energy() > 8 and not gw.skills.has_effect("WAY_OF_PERFECTION"):
                gw.skills.use_skill(MESMER_WAY_OF_PERFECTION)
        else:
            self.keep_up_whirling_defense()
            if not gw.skills.has_effect("WHIRLING_DEFENSE"):
                gw.skills.use_skill(RANGER_UNSEEN_FURY)

    def keep_up_whirling_defense(self):
        for skill in (RANGER_WHIRLING_DEFENSE, RANGER_DWARVEN_STABILITY):
            if energy() > 8:
                gw.skills.use_skill(skill)

    def keep_up_obsidian_flesh(self):
        for skill in (ELEMENTAL_LORD, AURA_OF_RESTORATION):
            if self.since(skill) > 50 and energy() > 8:
                self.use_now(skill)
        ready = gw.skills.is_recharged
        if ready(OBSIDIAN_FLESH) and self.since(OBSIDIAN_FLESH) > 14:
            wait_for_energy(8, ENERGY_LIMIT)
            gw.skills.use_skill(GLYPH_OF_SWIFTNESS)
            wait_for_energy(32, ENERGY_LIMIT)
            self.use_now(OBSIDIAN_FLESH)
        if ready(STONEFLESH_AURA) and self.since(STONEFLESH_AURA) > 10 and not ready(OBSIDIAN_FLESH):
            wait_for_energy(12, ENERGY_LIMIT)
            self.use_now(STONEFLESH_AURA)

    def use_now(self, skill):
        gw.skills.use_skill(skill)
        # Also if it failed, as in the original
        self.used[skill] = gw.now()

    def kill(self):
        before = gw.agents.foes_in_range(KILL_RANGE)
        gw.skills.start_hero_skill(MONK, EDGE_OF_EXTINCTION)
        until = gw.now() + KILL_LIMIT
        adjacent_at = gw.now()
        while gw.agents.foes_in_range(KILL_RANGE) > 0 and gw.now() < until and not is_monk_dead():
            gw.sleep_about(0.1)
            self.survive()
            if self.profession == "ranger":
                # `survive` has renewed Whirling Defense already
                continue
            # The visages only work on foes this close
            if gw.agents.foes_in_range(ADJACENT) > 0:
                adjacent_at = gw.now()
            elif gw.now() - adjacent_at > 10:
                raise gw.Error("the Margonites that are left do not come close any more")
            self.use_visages()
            gw.agents.check_alive()
        killed = max(before - gw.agents.foes_in_range(KILL_RANGE), 0)
        # The original calls this a success too
        (gw.info if killed else gw.warn)(f"Killed {killed} Margonites")

    def use_visages(self):
        # Against being knocked down while casting
        if energy() > 8:
            gw.skills.use_skill(self.i_am_unstoppable)
        self.use_visage(self.ancestors_visage, "ANCESTORS_VISAGE")
        if self.profession == "assassin":
            self.use_visage(ASSASSIN_SYMPATHETIC_VISAGE, "SYMPATHETIC_VISAGE")
        elif self.is_elementalist:
            self.use_visage(ELEMENTALIST_SYMPATHETIC_VISAGE, "SYMPATHETIC_VISAGE")
        elif energy() < 20:
            # As in the original without a foe as target, so it may do nothing
            gw.skills.use_skill(MESMER_LIGHTBRINGERS_GAZE)
            gw.sleep_about(0.1)

    def use_visage(self, slot, name):
        if energy() > 20 and not gw.skills.has_effect(name):
            gw.skills.use_skill(slot)


def wait_for_energy(least, limit):
    until = gw.now() + limit
    while energy() < least and gw.now() < until:
        gw.agents.check_alive()
        gw.sleep_about(0.2)
