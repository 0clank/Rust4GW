"""Gets the materials for 10 consets out of the storage chest and from the traders, and goes to the first crafter.

Ported from src/utilities/ConsetBuyer.au3 of BotsHub, by GitHub Copilot, Copyright 2026, Apache License 2.0. Changed: written in
Python for Rust4GW. It has a limit for the gold, puts back what is left, and ends if something cannot be bought.
"""

import math

import gw

CONSETS = 10
MATERIALS = {
    "IRON_INGOT": 100 * CONSETS,
    "PILE_OF_GLITTERING_DUST": 100 * CONSETS,
    "FEATHER": 50 * CONSETS,
    "BONE": 50 * CONSETS,
}
# The original takes up to 100000 out of the chest, for the materials and the crafting. The JSON file has the gold for that
CRAFTING = 750 * CONSETS
MOST_GOLD = 100_000 - CRAFTING

STACK = 250
# Traders sell so many at a time
TEN = 10

# If something is still missing after the first town, the rest is bought in the second
TOWNS = ["EYE_OF_THE_NORTH", "EMBARK_BEACH"]
CRAFTERS_AT = "EMBARK_BEACH"
EYJA = (3339, 616)


def run(gw):
    had_all = not missing()
    if not had_all:
        check_room()
        get_materials()
    if missing():
        raise gw.Error(f"not everything could be bought. Still missing: {missing()}")
    gw.travel.travel_to(CRAFTERS_AT)
    gw.move.go_to(EYJA)
    gw.npc.talk(EYJA)
    if gw.items.gold() < CRAFTING:
        gw.warn(f"The crafting costs {CRAFTING} gold, and you carry only {gw.items.gold()}")
    gw.info(f"Everything is there. Craft {CONSETS} Grails of Might here, then the rest at Kwat and Alcus Nailbiter")
    if had_all:
        # Another run would do nothing either
        raise gw.Refused("the materials are in your bags already, so nothing was bought. Craft the consets by hand")


def missing():
    """How many pieces of each material are not in the bags, without those that are complete."""
    left = {name: amount - gw.items.count_carried(name) for name, amount in MATERIALS.items()}
    return {name: count for name, count in left.items() if count > 0}


def check_room():
    """Not to spend anything if there is no room for all of it."""
    needed = sum(
        math.ceil(MATERIALS[name] / STACK) - math.ceil((MATERIALS[name] - count) / STACK)
        for name, count in missing().items()
    )
    free = gw.items.free_slots()
    if free < needed:
        raise gw.Refused(f"the materials need {needed} free slots in the bags, and there are {free}")


def all_gold():
    return gw.items.gold() + gw.items.stored_gold()


def get_materials():
    for name in missing():
        count = gw.items.take_from_storage(name, MATERIALS[name])
        if count:
            gw.info(f"Took {count} {name} out of the storage chest")
    before = all_gold()
    for town in TOWNS:
        if not missing():
            break
        gw.travel.travel_to(town)
        for name, count in missing().items():
            # Counted by what is gone, as a purchase that fails can have cost something too
            left = min(MOST_GOLD - (before - all_gold()), all_gold() - CRAFTING)
            amount = gw.items.count_carried(name) + math.ceil(count / TEN) * TEN
            try:
                gw.items.buy_material(name, amount, max(left, 0))
            except gw.Error as error:
                gw.warn(f"{name}: {error}")
    gw.info(f"The materials have cost {before - all_gold()} gold")
