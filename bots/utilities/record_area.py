"""Walks from an outpost to an area, vanquishes it and visits its NPCs. The recording tells where the foes stand."""

from visit_npcs import Tour

AREA = "SUNQUA_VALE"


def run(gw):
    gw.info("Walking to the area")
    gw.travel.walk_to(AREA)
    Tour(gw).run()
