"""VSF Perma Tank from its second part on: from the shrine or the entrance of Slavers' Exile.

Ported from src/missions/VSF Perma Tank Thommis.au3 of BotsHub, Copyright 2026, Apache License 2.0. Changed: written in Python
for Rust4GW.
"""

import gw
from vsf_perma_tank import SLAVERS_EXILE, WING, Tank, hold_thommis


def run(gw):
    if not gw.map.is_on(SLAVERS_EXILE) and not gw.map.is_on(WING):
        raise gw.Refused("this variant begins in Slavers' Exile or in the wing of Justiciar Thommis")
    hold_thommis(Tank(), first_step=1, steps=4)
