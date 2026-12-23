"""What the farms behind the Gate of Anguish have in common. No bot by itself."""

import gw
from gw import EARSHOT

LIGHTBRINGER_BLESSING = 0x85
# With so many points the original leaves the blessing out
ENOUGH_POINTS = 50_000


def go_out(way, arrival, name):
    """Leaves the outpost. The areas behind it all have its map ID, so only the place where the player arrives tells which one
    it is."""
    gw.travel.leave_outpost(way, "GATE_OF_ANGUISH")
    if gw.agents.player().distance_to(arrival) >= EARSHOT:
        raise gw.Error(f"the exit did not lead to {name}")


def take_blessing(at):
    """With it, foes bring points for the Lightbringer title."""
    try:
        points = gw.party.title_points("lightbringer")
    except gw.Error:
        points = 0
    if points >= ENOUGH_POINTS:
        return
    try:
        gw.npc.talk(at, dialogs=[LIGHTBRINGER_BLESSING])
    except gw.Error as error:
        gw.agents.check_alive()
        gw.warn(f"No blessing for the Lightbringer title: {error}")
    gw.sleep_about(0.5)
