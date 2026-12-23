"""The same as feathers_sin.py, without a rest between two groups.

Ported from src/farms/FeathersSinFast.au3 of BotsHub, by GitHub Copilot, after Feathers.au3 by caustic-kronos, Copyright 2026,
Apache License 2.0. Changed: written in Python for Rust4GW.
"""

import gw
from feathers import leave_harbor
from feathers_sin import PLACES, Farmer


def run(gw):
    leave_harbor()
    farmer = Farmer()
    gw.step(1, len(PLACES) + 1, "Running to the sensali")
    farmer.run_there()
    for number, place in enumerate(PLACES, start=2):
        gw.step(number, len(PLACES) + 1, f"Sensali group {number - 1}")
        farmer.clear(place)
    farmer.check_result()
