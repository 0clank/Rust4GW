"""Records the NPCs of all towns and outposts, by travelling to one after the other and searching it as Auto Explore does.

What is recorded is remembered in conf/notes/recorded_outposts.json. So a run can be stopped at any time, and another character
can go on with those that this one has not unlocked.
"""

import time

import gw

RECORDED = "recorded_outposts"

# Variants of the bot, with the campaign in the list of outposts. Without one, all of them
CAMPAIGNS = {
    "Prophecies": "Prophecies",
    "Factions": "Factions",
    "Nightfall": "Nightfall",
    "Eye of the North": "Eye of the North",
    "Battle Isles": "Core",
}

# Nobody gets out of there by travelling, and nobody gets back in. From The Catacombs to Ascalon Academy, from Green Hills County
# to Fort Ranik, and Piken Square
PRE_SEARING = [*range(145, 152), *range(160, 167), 779]

# Seconds. The recording needs a moment for the ground, its heights and the names, also where there is little to see
SHORTEST_STAY = 20
LONGEST_STAY = 30 * 60
# How often an outpost is begun again after the player got out of it, or the search has failed
TRIES = 2


def run(gw):
    gw.map.wait_loaded()
    recorded = gw.notes.load(RECORDED, {})
    outposts = choose(recorded)
    failed = []
    for number, outpost in enumerate(outposts, 1):
        gw.step(number, len(outposts), f"{outpost.name}, {outpost.region}")
        if record(outpost):
            # Another client may have recorded others meanwhile
            recorded = gw.notes.load(RECORDED, {})
            recorded[str(outpost.id)] = f"{outpost.name}, {time.strftime('%Y-%m-%d')}"
            gw.notes.save(RECORDED, recorded)
        else:
            failed.append(outpost)
    tell("Not recorded, because something went wrong", failed)
    if len(failed) == len(outposts):
        # Otherwise it would begin again and again
        raise gw.Refused(
            "nothing is left to record that this character can get to. The log says what is missing. To record "
            f"outposts again, delete conf/notes/{RECORDED}.json"
        )
    gw.info(f"Recorded {len(outposts) - len(failed)} towns and outposts")


def choose(recorded):
    """Those that are left and to which the character can travel. Tells what is left out."""
    campaign = CAMPAIGNS.get(gw.variant())
    is_pre_searing = gw.map.id() in PRE_SEARING
    unlocked = gw.world.unlocked()
    chosen, locked, decorated = [], [], []
    for outpost in gw.world.outposts():
        if campaign not in (None, outpost.campaign) or str(outpost.id) in recorded:
            continue
        if (outpost.id in PRE_SEARING) != is_pre_searing:
            continue
        if not unlocked & {outpost.id, outpost.id_today}:
            locked.append(outpost)
        elif outpost.id_today != outpost.id:
            # It is another map with other NPCs
            decorated.append(outpost)
        else:
            chosen.append(outpost)
    tell("Left out, because this character has not unlocked them", locked)
    tell("Left out until the festival there is over", decorated)
    return chosen


def tell(what, outposts):
    if outposts:
        gw.warn(f"{what} ({len(outposts)}): {', '.join(outpost.name for outpost in outposts)}")


def record(outpost):
    """Travels there and searches it. False if that did not work."""
    for _ in range(TRIES):
        try:
            gw.travel.travel_to(outpost.id)
        except gw.Error as error:
            gw.warn(f"{error}")
            return False
        try:
            if search():
                return True
            gw.warn(f"The player got out of {outpost.name}")
        except gw.Error as error:
            gw.warn(f"Searching {outpost.name} has failed: {error}")
            # The connection may be lost
            gw.map.wait_loaded()
    return False


def search():
    """The same search as in Auto Explore. False if the player is on another map now."""
    start = gw.now()
    ended = gw.fight.sweep(hunt=False, until=lambda: gw.now() - start > LONGEST_STAY)
    if ended != gw.Ended.DONE:
        return False
    gw.sleep(max(0, start + SHORTEST_STAY - gw.now()))
    return True
