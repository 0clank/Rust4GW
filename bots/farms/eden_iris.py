"""Looks for a red iris flower at four places in Lakeside County, and picks it up.

Ported from src/farms/EdenIris.au3 of BotsHub, by caustic-kronos and Gahais, Copyright 2025 caustic-kronos,
Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw

WAY_OUT = [(-11600, -6250), (-11000, -6250)]
WAY_BACK = [(-11000, -6250), (-11600, -6250)]
# After where the player arrives
PLACES = [(-11000, -7850), (-11200, -10500), (-10500, -13000)]


def run(gw):
    gw.travel.leave_outpost(WAY_OUT, "LAKESIDE_COUNTY", WAY_BACK)
    if pick_up_iris():
        return
    for place in PLACES:
        gw.move.run_to(place)
        if pick_up_iris():
            return
    gw.agents.check_alive()
    raise gw.Error("there was no iris this time")


def pick_up_iris():
    flowers = gw.items.on_ground("RED_IRIS_FLOWER")
    if not flowers:
        return False
    at = flowers[0].position
    gw.info(f"Iris at {at.x:.0f}, {at.y:.0f}")
    return gw.items.pick_up(flowers[0], timeout=20)
