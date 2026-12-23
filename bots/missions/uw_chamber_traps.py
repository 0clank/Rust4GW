"""Kills two groups of Aatxes in the first room of the Underworld with traps, as a ranger alone.

Ported from src/farms/UWChamberTraps.au3 of BotsHub, Copyright 2025 caustic-kronos, Apache License 2.0. Changed: written in
Python for Rust4GW. It turns back at once if an Aatxe fights already, and full energy is what the character really has.
"""

import gw
from gw import COMPASS, EARSHOT, SPELLCAST
from realm import UNDERWORLD, enter

# The skills of the build in the JSON file. Arcane Echo and Echo turn into copies of what is used after them
TRAPPERS_SPEED = 1
ARCANE_ECHO = 2
ECHO = 3
DUST_TRAP = 4
BARBED_TRAP = 5
FLAME_TRAP = 6
WHIRLING_DEFENSE = 7
ETHER_SIGNET = 8

# Energy a trap needs with this build
TRAPS = [(DUST_TRAP, 12), (BARBED_TRAP, 4), (FLAME_TRAP, 4)]
# With the equipment that the bot asks for
FULL_ENERGY = 55

AATXES = (2389, 2390)
DYING_NIGHTMARE = 2318
# How close foes notice the player
AGGRO = EARSHOT + 10
AGGRO_STEP = 200

FIRST_SPOT = (1363, 7411)
FIRST_NICHE = (1397, 7512)
SECOND_SPOT = (142, 6191)

KILL_LIMIT = 30
# The original has no limit for this
ENERGY_LIMIT = 3 * 60


def run(gw):
    play()


def play(with_scroll=False):
    gw.step(1, 5, "Entering the Underworld")
    enter(UNDERWORLD, with_scroll)

    gw.step(2, 5, "Laying traps for the first group")
    walk([FIRST_SPOT])
    kill_nightmare()
    lay_first_traps()
    walk([FIRST_NICHE])
    kill_nightmare()
    lay_more_traps()
    lay_last_traps()
    gw.step(3, 5, "Killing the first group")
    walk([(951, 7859)])
    pull()
    walk([(1383, 7585)])
    gw.skills.use_skill(WHIRLING_DEFENSE)
    lay_extra_traps()
    kill()

    gw.step(4, 5, "Laying traps for the second group")
    walk([(700, 7000), (200, 6550), SECOND_SPOT])
    wait_for_energy(SECOND_SPOT)
    kill_nightmare()
    lay_first_traps()
    kill_nightmare()
    lay_more_traps()
    lay_last_traps()
    gw.step(5, 5, "Killing the second group")
    walk([(-260, 6380)])
    pull()
    # Before the way back: they are all around on the stairs
    gw.skills.use_skill(WHIRLING_DEFENSE)
    gw.move.run_through((-432, 6536), timeout=2 * 60, spread=100)
    walk([(-258, 6556), (-28, 6547), (190, 6476), (278, 6329), (400, 6150)])
    lay_extra_traps()
    kill()


def walk(points):
    for point in points:
        gw.move.run_to(point)


# Traps


def use(skill):
    is_used = gw.skills.use_skill(skill)
    gw.sleep_about(0.25)
    return is_used


def use_if_recharged(skill):
    if gw.skills.is_recharged(skill):
        use(skill)


def use_ether_signet():
    """It only works with less than 6 energy."""
    if gw.agents.player().energy < 5 and gw.skills.is_recharged(ETHER_SIGNET):
        gw.skills.use_skill(ETHER_SIGNET)
        gw.sleep_about(0.5)


def lay_first_traps():
    use_if_recharged(TRAPPERS_SPEED)
    use_ether_signet()
    use(ARCANE_ECHO)
    use(ECHO)
    use(DUST_TRAP)
    # A copy of Echo by now
    use(ARCANE_ECHO)
    # A copy of Dust Trap, and so is the other one after it
    use(ECHO)
    use_ether_signet()
    use(ARCANE_ECHO)
    use(BARBED_TRAP)
    use(FLAME_TRAP)
    # If it still is a copy
    use_if_recharged(ARCANE_ECHO)
    gw.agents.check_alive()


def lay_more_traps():
    wait_for_dust_trap()
    use_if_recharged(TRAPPERS_SPEED)
    use(DUST_TRAP)
    use(ECHO)
    # A copy of Dust Trap, which recharges soon
    until = gw.now() + 10
    while not gw.skills.is_recharged(ECHO) and gw.now() < until:
        gw.agents.check_alive()
        gw.sleep(0.2)
    use(ECHO)
    use_if_recharged(ETHER_SIGNET)
    use_if_recharged(ARCANE_ECHO)
    wait_for_dust_trap()
    use(ECHO)
    use(DUST_TRAP)
    use(ECHO)
    use_ether_signet()
    gw.agents.check_alive()


def wait_for_dust_trap():
    until = gw.now() + 35
    while not gw.skills.is_recharged(DUST_TRAP) and gw.now() < until:
        gw.agents.check_alive()
        use_ether_signet()
        kill_nightmare()
        gw.sleep(0.2)


def lay_last_traps():
    """Right before the Aatxes are pulled."""
    laid = [gw.skills.use_skill(trap) for trap in (BARBED_TRAP, FLAME_TRAP)]
    if not all(laid):
        gw.info(f"Laid only {sum(laid)} of the last 2 traps")


def lay_extra_traps():
    """All that is recharged, with as many copies of Dust Trap as possible."""
    use_ether_signet()
    has_echo = gw.skills.is_recharged(ECHO)
    if gw.skills.is_recharged(DUST_TRAP):
        if has_echo and gw.skills.is_recharged(ARCANE_ECHO):
            order = [ARCANE_ECHO, ECHO, DUST_TRAP, ARCANE_ECHO, ECHO, ARCANE_ECHO]
        elif has_echo:
            order = [ECHO, DUST_TRAP, ECHO]
        else:
            order = [DUST_TRAP]
        for skill in order:
            use(skill)
    use_ether_signet()
    use_if_recharged(BARBED_TRAP)
    use_if_recharged(FLAME_TRAP)
    use_ether_signet()


# Foes


def attack_nightmare():
    """False if there is no Dying Nightmare near."""
    nightmare = next((foe for foe in gw.agents.foes(SPELLCAST) if foe.model == DYING_NIGHTMARE), None)
    if nightmare is None:
        return False
    gw.agents.attack(nightmare)
    gw.sleep(1.5)
    gw.agents.check_alive()
    return True


def kill_nightmare():
    for _ in range(9):
        if not attack_nightmare():
            return


def wait_for_energy(spot):
    """A Dying Nightmare can come meanwhile. It shows by the health that the player loses."""
    until = gw.now() + ENERGY_LIMIT
    me = gw.agents.player()
    while me.energy < min(FULL_ENERGY, me.max_energy):
        if gw.now() > until:
            raise gw.Error("the energy did not come back in time")
        gw.sleep(0.3)
        gw.agents.check_alive()
        now = gw.agents.player()
        if points_lost(me, now) > 10:
            foes = gw.agents.foes()
            for _ in range(4 if foes else 0):
                gw.agents.attack(foes[0])
                gw.sleep(1.8)
                gw.agents.check_alive()
            walk([spot])
        use_ether_signet()
        me = gw.agents.player()


def points_lost(before, now):
    if now.health_points is None or now.health <= 0:
        return 0
    return (before.health - now.health) * now.health_points / now.health


def pull():
    """To the edge of where the nearest Aatxe notices the player, and one step further. More would cost the head start."""
    nearest = next((foe for foe in gw.agents.foes(COMPASS) if foe.model in AATXES), None)
    if nearest is None:
        gw.warn("There is no Aatxe to pull")
        return
    if nearest.is_fighting and nearest.distance_to(gw.agents.player()) <= AGGRO:
        return
    gw.move.approach(nearest, AGGRO)
    gw.agents.check_alive()
    x, y = gw.agents.player().position
    to_x, to_y = nearest.position
    distance = nearest.distance_to((x, y))
    if distance < 1:
        return
    part = min(AGGRO_STEP / distance, 1)
    gw.move.run_to((x + (to_x - x) * part, y + (to_y - y) * part))
    gw.move.cancel()


def kill():
    """Goes on in the end with those that are still there."""
    until = gw.now() + KILL_LIMIT
    while gw.now() <= until:
        gw.sleep(1)
        gw.agents.check_alive()
        if attack_nightmare():
            continue
        for trap, energy in TRAPS:
            if gw.skills.is_recharged(trap) and gw.agents.player().energy >= energy:
                until_laid = gw.now() + 2.5
                gw.skills.use_skill(trap)
                gw.sleep(max(until_laid - gw.now(), 0))
        use_ether_signet()
        if gw.agents.foes_in_range(EARSHOT) == 0:
            break
    gw.sleep(0.5)
    gw.items.pick_up_items()
    gw.agents.check_alive()
