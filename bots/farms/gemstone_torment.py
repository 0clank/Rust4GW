"""Jumps into two groups of Ravenheart Gloom under Obsidian Flesh, and kills them with fire.

Ported from src/farms/GemstoneTorment.au3 of BotsHub, by TonReuf and Gahais, Apache License 2.0. Changed: written in Python for
Rust4GW.
"""

import gw
from gate_of_anguish import go_out, take_blessing
from gw import EARSHOT, NEARBY, SPELLCAST, SPIRIT

WAY_OUT = [(6798, -15867), (5487, -17983), (6489, -20099), (6700, -21250)]
ARRIVAL = (16034, 1244)
BLESSING = (16457, 1801)

# The skills of the build in the JSON file
DEATHS_CHARGE = 1
ELEMENTAL_LORD = 2
GLYPH_OF_ELEMENTAL_POWER = 3
OBSIDIAN_FLESH = 4
METEOR_SHOWER = 5
LAVA_FONT = 6
FLAME_BURST = 7
RODGORTS_INVOCATION = 8

# Set 1 has more energy, set 2 a staff for longer enchantments
FOCUS = 1
STAFF = 2

FIRST_GROUP = (10828, 10583)
# Around the group with the pillar of eyes
TO_SECOND_GROUP = [
    (11035, 11944),
    (11170, 14185),
    (11335, 14928),
    (11735, 15908),
    (12170, 17079),
    (13566, 16981),
    (14938, 17129),
]
SECOND_GROUP = (15248, 16661)
CURSE_OF_DARKNESS = 5244

# Foes notice the player at 1010
STOP_AT = EARSHOT + 10 + 150
# From further away the original walks closer before it uses a skill
CAST_RANGE = 1185
POINT_LIMIT = 180
# The original has no limit for these two
EDGE_LIMIT = 60
ENERGY_LIMIT = 120


def run(gw):
    gw.step(1, 4, "Running to the first group")
    go_out(WAY_OUT, ARRIVAL, "Ravenheart Gloom")
    change_weapons(STAFF)
    # After changing them: the staff has less energy than the focus
    max_energy = gw.agents.player().max_energy
    take_blessing(BLESSING)
    run_to((15125, 2794))
    run_to((15561, 5241))
    stand(5)
    began = gw.now()
    cast(OBSIDIAN_FLESH)
    stand(began + 2 - gw.now())
    run_to((12304, 9022))
    go_to_edge(FIRST_GROUP, nearest_foe)
    wait_until_ready([OBSIDIAN_FLESH], max_energy, 15)

    gw.step(2, 4, "First group")
    prepare()
    foe = nearest_foe_in_the_south()
    if foe is not None:
        go_to_edge(foe.position, nearest_foe)
    cast(OBSIDIAN_FLESH)
    change_weapons(FOCUS, 0.5)
    kill()
    gw.items.pick_up_items()

    gw.step(3, 4, "Running to the second group")
    change_weapons(STAFF)
    for point in TO_SECOND_GROUP:
        run_to(point)
    go_to_edge(SECOND_GROUP, nearest_curse)
    wait_until_ready([ELEMENTAL_LORD, OBSIDIAN_FLESH, METEOR_SHOWER], max_energy, 0, survive)

    gw.step(4, 4, "Second group")
    prepare()
    gw.sleep_about(0.25)
    cast(OBSIDIAN_FLESH)
    change_weapons(FOCUS, 0.5)
    kill(nearest_curse)
    gw.items.pick_up_items()


def change_weapons(set, pause=0.25):
    gw.party.change_weapon_set(set)
    gw.sleep_about(pause)


def run_to(point):
    if not gw.move.run_through(point, on_the_way, timeout=POINT_LIMIT, spread=200, charge_with=DEATHS_CHARGE):
        raise gw.Error(f"did not get to {point} in Ravenheart Gloom")


def on_the_way():
    survive()
    gw.items.open_chests(SPIRIT, survive)


def survive():
    """Jumps to the foe furthest away when there is not much health left."""
    me = gw.agents.player()
    if me.health >= 0.4 or me.health >= 0.3 and not me.has_condition:
        return
    foes = gw.agents.foes(SPELLCAST)
    if foes and me.energy > 5:
        gw.skills.use_skill(DEATHS_CHARGE, foes[-1])


def stand(seconds):
    until = gw.now() + seconds
    while gw.now() < until:
        gw.agents.check_alive()
        gw.sleep_about(0.1)


def nearest_foe():
    return next(iter(gw.agents.foes()), None)


def nearest_curse():
    return next((foe for foe in gw.agents.foes() if foe.model == CURSE_OF_DARKNESS), None)


def nearest_foe_in_the_south():
    """The first group is there. Others are in the west, the north and the east."""
    south = gw.agents.player().position.y - 300
    return next((foe for foe in gw.agents.foes() if foe.position.y < south), None)


def go_to_edge(point, find):
    """Goes towards a point, but not so close to a foe that it notices the player."""
    until = gw.now() + EDGE_LIMIT
    while gw.agents.player().distance_to(point) > NEARBY:
        gw.agents.check_alive()
        if gw.now() > until:
            raise gw.Error(f"did not get to {point} in Ravenheart Gloom")
        survive()
        foe = find()
        if foe is not None and foe.distance_to(gw.agents.player()) < STOP_AT:
            break
        gw.move.start(point)
        gw.sleep_about(0.2)
    gw.move.cancel()
    gw.agents.check_alive()


def wait_until_ready(skills, max_energy, least, meanwhile=lambda: None):
    began = gw.now()
    while True:
        gw.agents.check_alive()
        is_ready = all(gw.skills.is_recharged(skill) for skill in skills)
        passed = gw.now() - began
        if passed >= least and is_ready and gw.agents.player().energy >= max_energy - 0.5:
            return
        if passed > ENERGY_LIMIT:
            gw.warn("The energy did not come back in time, so the fight begins without all of it")
            return
        meanwhile()
        gw.sleep_about(0.1)


def prepare():
    gw.sleep_about(0.15)
    cast(ELEMENTAL_LORD)
    cast(GLYPH_OF_ELEMENTAL_POWER)
    gw.agents.check_alive()


def cast(skill, foe=None):
    if foe is not None:
        gw.move.approach(foe, CAST_RANGE)
    gw.skills.use_skill(skill, foe)


def kill(find=nearest_foe):
    gw.agents.check_alive()
    nearest = find() or nearest_foe()
    if nearest is None:
        raise gw.Error("there are no foes to kill in Ravenheart Gloom")
    middle = gw.agents.middle_of_foes(nearest, SPELLCAST) or nearest.position
    target = next(iter(gw.agents.foes(around=middle)), nearest)
    gw.agents.change_target(target)
    cast(DEATHS_CHARGE, target)
    target = nearest_foe()
    if target is not None:
        cast(METEOR_SHOWER, target)
    cast(LAVA_FONT)
    cast(FLAME_BURST)
    if target is not None:
        cast(RODGORTS_INVOCATION, target)
    # For the meteors
    gw.sleep_about(1.5)
    gw.agents.check_alive()
