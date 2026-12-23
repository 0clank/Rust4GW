"""Defends the Halcyon in Boreas Seabed and kills the waves of outcasts with Rotting Flesh and the spirits of a ranger.

Ported from src/farms/OutcastHalcyon.au3 of BotsHub, Copyright 2026, Apache License 2.0. Changed: written in Python for
Rust4GW. The original was still in its test mode; this is what it does without it.
"""

import gw
from gw import SPELLCAST, SPIRIT

QUEST = "PROTECT_THE_HALCYON"
# ID_QUEST_PROTECT_THE_HALCYON in GWA2_ID_Quests.au3, and the answer that takes its reward
QUEST_ID = 411
TAKE_REWARD = 0x800007 | QUEST_ID << 8

TO_LEXIS = [(7340, -2100), (7320, -1750)]
LEXIS = (7244, -1439)
LEXIS_MODEL = 3654
WAY_OUT = [(3746, 5272), (3543, 5561), (3462, 6014), (3472, 7340), (3478, 7425)]

TO_RION = [(13414, -9681), (12314, -7676), (11382, -4629), (11117, -4161)]
# Tried one after the other if no guard is in sight
CLOSER_TO_RION = {4: (11040, -4020), 7: (10930, -3860)}
RION = (10631, -3441)
RION_MODEL = 3215
# How close to Rion the player talks, and around him who is a guard, and who is in the way
TALK_RANGE = 160
GUARD_RANGE = 1400
DANGER_RANGE = 900

HOLD = (9334, -6175)
TO_HOLD = [(10351, -6043), (9666, -6225), HOLD]
WAVE_CENTER = (9726, -6197)
SHIP = (11186, -5218)
BEHIND_SHIP = (10577, -4982)
TO_LOOT = [(10983, -4670), (11133, -4897), (11251, -4984)]
# Close enough to a point of a path, and to the place where the player holds out
REACHED = 240
AT_HOLD = 260

# The skills of the build in the JSON file
ROTTING_FLESH = 1
LACERATE = 2
TOXICITY = 3
EDGE_OF_EXTINCTION = 4
EBON_ESCAPE = 5
# Ebon Vanguard Assassin Support
ASSASSIN = 6
NECROSIS = 7
RUN_AS_ONE = 8
SPIRITS = (LACERATE, TOXICITY, EDGE_OF_EXTINCTION)

# Skills by which the guards are told apart: GWA2_ID_Skills.au3
UNHOLY_FEAST = (110, 3058)
VENGEFUL_WAS_KHANHEI = 790
# A spirit of theirs that does not have the type of one
DISPLACEMENT = 4268

MOST_WAVES = 10
MOST_ATTEMPTS = 4
FIGHT_LIMIT = 95
# With this much health left, the player hides behind the ship
HIDE_AT = 0.1
WAVE_RANGE = 1700


def run(gw):
    gw.step(1, 6, "Taking the quest of Captain Lexis")
    # What Rion offers is needed later. If that does not work, it shows here
    gw.npc.watch_dialogs()
    gw.quests.abandon(QUEST)
    take_quest()
    gw.step(2, 6, "Going to Rion")
    gw.travel.travel_to("ZOS_SHIVROS_CHANNEL")
    gw.travel.leave_outpost(WAY_OUT, "BOREAS_SEABED_EXPLORABLE", resign=False)
    follow(TO_RION, 120)
    gw.step(3, 6, "Killing the guards of Rion")
    kill_guards()
    clear_around_rion(30, 3.5)
    gw.step(4, 6, "Talking to Rion")
    clear_around_rion(12, 1.5)
    talk_to_rion()
    follow(TO_HOLD, 90)
    if gw.agents.player().distance_to(HOLD) > AT_HOLD:
        raise gw.Error("did not get to the place where the bot holds out")
    gw.step(5, 6, "Killing the outcasts")
    defend_ship()
    gw.step(6, 6, "Picking up loot")
    follow(TO_LOOT, 35)
    wait(0.9)
    gw.items.pick_up_items()
    gw.agents.check_alive()


def wait(seconds):
    gw.sleep_about(seconds)
    gw.agents.check_alive()


def is_ready(skill):
    return gw.skills.is_recharged(skill)


def use_if_ready(skill, target=None):
    return is_ready(skill) and gw.skills.use_skill(skill, target)


def go_to(point, limit, precision=REACHED):
    """False if it does not get there."""
    return gw.move.run_to(point, precision, lambda: gw.skills.start_skill(RUN_AS_ONE), limit)


def follow(path, limit):
    for point in path:
        if not go_to(point, limit):
            raise gw.Error(f"did not get to {point}")


# The quest


def take_quest():
    for _ in range(4):
        for point in TO_LEXIS:
            gw.move.run_to(point, 220, timeout=60)
            gw.sleep_about(0.12)
        gw.move.run_to(LEXIS, 120, timeout=60)
        # The models are only known a moment after loading. Without his, it takes whoever stands there
        gw.npc.talk(LEXIS, LEXIS_MODEL if happens(5, sees_lexis) else None, [0x84])
        try:
            gw.quests.take(QUEST)
            return
        except gw.CommandLost as error:
            gw.warn(f"Captain Lexis did not give the quest: {error}")
        gw.sleep_about(0.55)
    raise gw.Error("could not take the quest Protect the Halcyon. It may not be available to this character")


def sees_lexis():
    return any(agent.model == LEXIS_MODEL for agent in gw.agents.all())


def happens(seconds, what):
    """Whether it happens in this time."""
    until = gw.now() + seconds
    while not what():
        if gw.now() >= until:
            return False
        gw.sleep_about(0.18)
    return True


# Rion


def is_foe(agent):
    return agent is not None and agent.allegiance == "foe" and not agent.is_dead


def nearest_to_kill(around, distance):
    """The nearest foe that is no spirit."""
    return next((foe for foe in gw.agents.foes(distance, around) if foe.model != DISPLACEMENT), None)


def find_guard():
    return nearest_to_kill(RION, GUARD_RANGE)


def is_spirit(agent):
    return agent.allegiance == "spirit" or agent.is_spirit


def threats():
    """Foes and spirits that are close to Rion, the nearest first. The player has no spirits yet."""
    around = [
        agent
        for agent in gw.agents.all()
        if agent.allegiance in ("foe", "spirit") and not agent.is_dead and agent.distance_to(RION) <= DANGER_RANGE
    ]
    return sorted(around, key=lambda agent: agent.distance_to(RION))


def wait_for_guard():
    for number in range(1, 10):
        if guard := find_guard():
            return guard
        wait(0.28)
        if number in CLOSER_TO_RION:
            go_to(CLOSER_TO_RION[number], 30, 100)
    if guard := find_guard():
        return guard
    raise gw.Error("there are no guards around Rion")


def kill_guards():
    """There are two kinds. Those with Unholy Feast get Necrosis only while they use it, ritualists all the time."""
    guard = wait_for_guard()
    began = gw.now()
    is_ritualist = uses_feast = feast_is_answered = False
    spirits_seen = 0
    far_since = None
    while gw.now() - began < 70:
        gw.agents.check_alive()
        guard = gw.agents.agent(guard)
        if not is_foe(guard):
            guard = find_guard()
            if guard is None:
                return
        if gw.agents.player().distance_to(guard) > SPELLCAST + 200:
            far_since = far_since or gw.now()
            if gw.now() - far_since > 9:
                guard = find_guard() or guard
                far_since = None
            gw.move.start(guard)
            gw.sleep_about(0.22)
            continue
        far_since = None
        gw.agents.change_target(guard)
        use_if_ready(ASSASSIN, guard)

        if guard.skill in UNHOLY_FEAST:
            uses_feast = True
            if not feast_is_answered:
                feast_is_answered = use_if_ready(NECROSIS, guard)
        else:
            feast_is_answered = False
        if not uses_feast and not is_ritualist:
            waited = gw.now() - began
            spirits_seen += any(is_spirit(agent) for agent in threats())
            is_ritualist = (
                guard.skill == VENGEFUL_WAS_KHANHEI
                or spirits_seen >= 3 and waited > 3.5
                or guard.profession == "ritualist" and waited > 10
            )
            if is_ritualist:
                use_if_ready(ROTTING_FLESH, guard)
        if is_ritualist and not uses_feast:
            use_if_ready(NECROSIS, guard)
        gw.sleep_about(0.17)
    raise gw.Error("the guards of Rion still live, but the time is over")


def clear_around_rion(limit, quiet):
    """Until nobody was there for this long."""
    until = gw.now() + limit
    clear_since = gw.now()
    while gw.now() < until:
        around = threats()
        if not around:
            if gw.now() - clear_since >= quiet:
                return
            wait(0.18)
            continue
        threat = around[0]
        gw.agents.change_target(threat)
        has_used = use_if_ready(ASSASSIN, threat)
        if not is_spirit(threat) and threat.model != DISPLACEMENT:
            if not has_used:
                use_if_ready(NECROSIS, threat)
            gw.agents.attack(threat)
        wait(0.22)
        clear_since = gw.now()
    raise gw.Error("there are still foes around Rion, but the time is over")


def talk_to_rion():
    """The original clicks with the mouse where the first answer should be. Here it is read and given."""
    for _ in range(2):
        go_to(RION, 8, TALK_RANGE)
        gw.npc.talk(RION, RION_MODEL)
        if happens(3, gw.npc.offers):
            break
        gw.agents.check_alive()
    else:
        raise gw.Error("Rion offers no answer")
    # Their texts come a moment later
    gw.sleep_about(0.5)
    given = set()
    for _ in range(2):
        offers = [offer for offer in gw.npc.offers() if offer[0] not in given | {TAKE_REWARD}]
        # Those about the quest first
        offers.sort(key=lambda offer: offer[0] >> 8 != TAKE_REWARD >> 8)
        for number, text in offers:
            gw.info(f"Rion offers {number:#x}: {text or 'text not known'}")
        if not offers:
            break
        given.add(offers[0][0])
        gw.npc.answer([offers[0][0]])
        if happens(3.5, have_outcasts_come):
            return
        gw.agents.check_alive()
    if not given:
        raise gw.Error("Rion offers nothing but the reward")
    # The first wave decides whether it worked
    gw.warn("No outcasts are in sight yet")


def have_outcasts_come():
    return any(gw.agents.foes_in_range(WAVE_RANGE, around) >= 4 for around in (WAVE_CENTER, RION))


# The waves


def defend_ship():
    for wave in range(1, MOST_WAVES + 1):
        gw.info(f"Waiting for wave {wave}")
        wait_until_they_stand_together(wave)
        gw.info(f"Fighting wave {wave}")
        fight()
        if is_over():
            return
    raise gw.Error("the outcasts still come, so the loot cannot be picked up")


def biggest_group():
    groups = [gw.agents.foes(WAVE_RANGE, around) for around in (WAVE_CENTER, HOLD, SHIP)]
    return max(groups, key=len)


def wait_until_they_stand_together(wave):
    is_first = wave == 1
    # They need this long to come. The original waits less if they are there already
    pause = {1: 0, 2: 52}.get(wave, 65)
    enough = 3 if is_first else 4
    packed_spread, packed_needed = (500, 5) if is_first else (540, 4)
    stable_spread = 620 if is_first else 650
    limit = 230 if is_first else 170
    began = gw.now()
    stable = packed = settled = most = 0
    before = (0, gw.Position(0, 0), 999999)
    while gw.now() - began < limit:
        gw.agents.check_alive()
        foes = biggest_group()
        most = max(most, len(foes))
        waited = gw.now() - began
        if waited < pause and len(foes) >= 5:
            pause = 0
        if waited < pause or len(foes) < enough:
            if is_first and most == 0 and waited > 90:
                raise gw.Error("no outcasts came, so Rion did not begin the fight")
            gw.sleep_about(1.4)
            continue

        some = [foe.position for foe in foes[:18]]
        middle = gw.Position(sum(at.x for at in some) / len(some), sum(at.y for at in some) / len(some))
        spread = sum(at.distance_to(middle) for at in some) / len(some)
        old_count, old_middle, old_spread = before
        before = (len(foes), middle, spread)
        more = abs(len(foes) - old_count)
        moved = max(abs(middle.x - old_middle.x), abs(middle.y - old_middle.y))
        spread_change = abs(spread - old_spread)
        stable = stable + 1 if more <= 2 and moved < 35 and spread_change < 45 else 0
        packed = packed + 1 if len(foes) >= 8 and spread <= packed_spread else 0
        together = stable >= 5 and spread <= stable_spread or packed >= packed_needed
        settled = settled + 1 if together and more <= 1 and moved < 18 and spread_change < 20 else 0
        if settled >= 3:
            return
        gw.sleep_about(1.5)
    if is_first and most >= 3:
        gw.warn("The first wave does not stand still, fighting anyway")
        return
    raise gw.Error("the outcasts do not stand together, but the time is over")


def fight():
    call_spirits()
    for _ in range(MOST_ATTEMPTS):
        if not rot():
            wait(0.9)
            if not rot():
                continue
        target = target_near_ship()
        if target is None:
            wait(0.6)
            continue
        if Fight(target).wear_down():
            hide_behind_ship()
        else:
            gw.warn("They have not lost enough health in time")
        finish_them()
        if is_quest_done() or go_to(HOLD, 35):
            return
    raise gw.Error("no outcast could be attacked")


def target_near_ship():
    return nearest_to_kill(HOLD, 2200) or nearest_to_kill(WAVE_CENTER, 2200)


def call_spirits():
    for spirit in SPIRITS:
        if is_ready(spirit):
            gw.skills.use_skill(spirit)
            wait(3.6)


def rot():
    """Rotting Flesh on the nearest foe, then Ebon Escape to a spirit away from it. False if there is no foe."""
    target = None
    until = gw.now() + 12
    while target is None:
        gw.agents.check_alive()
        target = (
            nearest_to_kill(gw.agents.player(), 1900)
            or nearest_to_kill(WAVE_CENTER, 1900)
            or nearest_to_kill(HOLD, 1900)
        )
        if target is None:
            if gw.now() >= until:
                return False
            gw.sleep(0.14)
    until = gw.now() + 7
    # It stays where it is until one comes close
    while gw.agents.player().distance_to(target) > SPELLCAST - 30 and gw.now() < until:
        wait(0.12)
        target = nearest_to_kill(gw.agents.player(), SPELLCAST + 140) or target

    gw.agents.change_target(target)
    gw.skills.use_skill(ROTTING_FLESH, target)
    if happens(7, lambda: not is_ready(ROTTING_FLESH) or gw.agents.player().is_dead):
        gw.agents.check_alive()
        escape(target)
    wait(0.35)
    return True


def escape(target):
    spirit = spirit_behind(target)
    if spirit is None or not is_ready(EBON_ESCAPE):
        return
    gw.agents.change_target(spirit)
    gw.sleep(0.06)
    gw.skills.start_skill(EBON_ESCAPE, spirit)
    gw.sleep(0.22)
    if is_ready(EBON_ESCAPE) and gw.agents.player().energy >= 5:
        gw.skills.use_skill(EBON_ESCAPE, spirit)
        gw.sleep(0.22)


def spirit_behind(target):
    """The own spirit that is furthest from the direction of the target, or the nearest if there is no direction."""
    me = gw.agents.player()
    spirits = [
        agent
        for agent in gw.agents.all()
        if agent.allegiance == "spirit" and not agent.is_dead and me.distance_to(agent) <= SPIRIT
    ]

    def towards_target(spirit):
        away = me.distance_to(spirit) * me.distance_to(target)
        (x, y), (spirit_x, spirit_y), (target_x, target_y) = me.position, spirit.position, target.position
        return ((spirit_x - x) * (target_x - x) + (spirit_y - y) * (target_y - y)) / away

    with_direction = [spirit for spirit in spirits if me.distance_to(spirit) > 0 and me.distance_to(target) > 0]
    if with_direction:
        return min(with_direction, key=lambda spirit: (towards_target(spirit), me.distance_to(spirit)))
    return min(spirits, key=me.distance_to, default=None)


class Fight:
    """Watches the health of one foe, as all of them lose it together."""

    def __init__(self, target):
        self.until = gw.now() + FIGHT_LIMIT
        self.begin_with(target)

    def begin_with(self, target):
        self.target = target.id
        self.first = self.lowest = target.health
        self.keep(target.health)

    def keep(self, health):
        """From here on it counts whether the health falls."""
        self.health = health
        self.since = gw.now()

    def current(self):
        """The target as it is now, None if it is gone."""
        target = gw.agents.agent(self.target)
        if not is_foe(target) or target.model == DISPLACEMENT:
            return None
        self.lowest = min(self.lowest, target.health)
        return target

    def wear_down(self):
        """Whether it is time to hide."""
        has_lacerated = has_rotted = False
        armed = gw.now()
        while gw.now() < self.until:
            gw.agents.check_alive()
            target = self.current()
            if target is None:
                target = target_near_ship()
                if target is None:
                    gw.sleep_about(0.25)
                    continue
                self.begin_with(target)
            health = target.health
            if is_time_to_hide(target):
                return True
            if health <= self.health - 0.01:
                self.keep(health)
            if not has_lacerated and 0.72 <= health <= 0.82 and is_ready(LACERATE):
                gw.skills.use_skill(LACERATE)
                has_lacerated = True
                gw.sleep(0.25)
            if has_rotted and health >= 0.72:
                has_rotted = False
                armed = gw.now()
            if not has_rotted and health <= 0.6 and gw.now() - armed >= 2.5 and is_ready(ROTTING_FLESH):
                has_rotted = rot()
            if gw.now() - self.since >= 9:
                nothing_happens = self.lowest >= 0.9 and self.first - self.lowest < 0.08
                they_heal = health >= self.lowest + 0.08 and health > 0.15
                if nothing_happens or they_heal:
                    if self.press_on():
                        return True
                    continue
                self.keep(health)
            gw.sleep_about(0.24)
        return False

    def press_on(self):
        """Uses all it has until the health falls again. Whether it is time to hide."""
        while gw.now() < self.until:
            gw.agents.check_alive()
            target = self.current()
            if target is None:
                target = target_near_ship()
                if target is None:
                    gw.sleep_about(0.26)
                    continue
                self.target = target.id
            if is_time_to_hide(target):
                return True
            call_spirits()
            while gw.agents.player().energy < 25 and gw.now() < self.until:
                target = self.current()
                if target is not None and is_time_to_hide(target):
                    return True
                wait(0.22)
            rot()
            wait(0.7)
            target = self.current()
            if target is None:
                self.since = gw.now()
                return False
            if target.health <= self.health - 0.01:
                self.keep(target.health)
                return False
        return False


def is_time_to_hide(target):
    foes = gw.agents.foes(around=WAVE_CENTER)
    near = foes[0] if foes and foes[0].model != DISPLACEMENT else target
    return min(target.health, near.health) <= HIDE_AT


def hide_behind_ship():
    """So that they die where the loot can be reached. Only walking, no skills that hurt."""
    gw.move.cancel()
    go_to(BEHIND_SHIP, 12)
    wait(3)
    go_to(HOLD, 15)


def count_outcasts():
    return max(gw.agents.foes_in_range(1800, around) for around in (WAVE_CENTER, HOLD, gw.agents.player()))


def finish_them():
    until = gw.now() + 45
    while (count := count_outcasts()) > 2:
        if gw.now() >= until:
            gw.warn(f"{count} outcasts still live, but the time is over")
            return
        if is_ready(ROTTING_FLESH):
            rot()
        wait(0.9)


def is_quest_done():
    return not gw.quests.is_in_log(QUEST) or gw.quests.has_reward(QUEST)


def is_over():
    """Whether nobody came for a minute. False once the next wave is there, or after a while."""
    until = gw.now() + 90
    nobody_since = many_since = None
    while gw.now() < until:
        gw.agents.check_alive()
        count = count_outcasts()
        if count > 0:
            nobody_since = None
        else:
            nobody_since = nobody_since or gw.now()
            if gw.now() - nobody_since >= 60:
                return True
        if count >= 4:
            many_since = many_since or gw.now()
            if gw.now() - many_since >= 12:
                return False
        else:
            many_since = None
        gw.sleep_about(0.35)
    return False
