#!/usr/bin/env python3
"""Works out from recordings how much each kind of foe heals others and hurts, for crates/gw-data/src/foes_in_fights.txt.

    python3 -I tools/foes-in-fights.py FOLDER_OF_RECORDINGS > crates/gw-data/src/foes_in_fights.txt

Reads all *.jsonl and *.jsonl.gz of the folder, a few at the same time, in about a minute.
"""

import collections
import glob
import gzip
import json
import multiprocessing
import os
import sys

# A fight is over when the party has hurt nobody for so many milliseconds
PAUSE = 8_000
# Foes may have begun so much earlier, and what they did hits so much later
BEFORE, AFTER = 6_000, 1_500
# Hits and heals, as the server names them
HITS = {"damage", "critical", "armor_ignoring"}
# If nobody knows the health of a foe or of somebody of the party
HEALTH, HEALTH_OF_BOSS, HEALTH_OF_PARTY = 720, 1_550, 480
# A kind counts as usual for its profession until it was seen in fights for much longer than this, in seconds
USUAL = 60
# Lower ones only stand around the first towns, and die at once
LEAST_LEVEL = 20

HEAD = """\
# What foes did in the recorded fights, in points of health for each second that they fought. Made by tools/foes-in-fights.py.
# Their model, what they healed others, what they took from the party, and from its spirits and minions. 0 is the usual one of a
# profession, for kinds that nobody has recorded.
"""


class Visit:
    """One stay on a map. Agents get the number of somebody who is gone, so each one that is seen anew gets its own here."""

    def __init__(self, party):
        self.party = party
        self.now = {}
        self.seen = []
        self.dead = {}
        self.health = {}
        self.hits = []
        self.acts = []

    def one(self, agent):
        return None if agent is None else self.now.get(agent, -1)

    def sees(self, line):
        old = self.now.get(line["agent"])
        if old is None or old in self.dead or self.seen[old]["model"] != line["model"]:
            self.now[line["agent"]] = len(self.seen)
            self.seen.append(line)


def visits(path):
    visit, party = None, None
    opens = gzip.open if path.endswith(".gz") else open
    with opens(path, "rt") as lines:
        for text in lines:
            try:
                line = json.loads(text)
            except ValueError:
                break
            kind = line["is"]
            if kind == "map":
                if visit:
                    yield visit
                visit = Visit(party) if line.get("explorable") else None
            elif kind == "party":
                party = {it["agent"] for it in line["members"]}
                if visit:
                    visit.party = party
            elif visit is None:
                continue
            elif kind == "seen":
                visit.sees(line)
            elif kind == "died":
                visit.dead.setdefault(visit.one(line["agent"]), line["t"])
            elif kind == "stats" and line.get("max_health"):
                visit.health[visit.one(line["agent"])] = line["max_health"]
            elif kind == "hit" and line.get("name") in HITS and line["part"]:
                at = line["t"] - line.get("ago", 0)
                who, by = visit.one(line["agent"]), visit.one(line.get("by"))
                visit.hits.append((at, who, line["agent"], by, line.get("by"), line["part"], line.get("points")))
            elif kind == "told" and str(line.get("name")).endswith("started"):
                visit.acts.append((line["t"] - line.get("ago", 0), visit.one(line["agent"])))
    if visit:
        yield visit


def sums(path):
    """By model: seconds, healed, taken from the party, taken from its spirits and minions."""
    found = collections.defaultdict(lambda: [0.0] * 4)
    kinds = {}
    for visit in visits(path):
        if not visit.party:
            continue
        side = [it["side"] for it in visit.seen]
        foes = {i for i, it in enumerate(visit.seen) if it["side"] == "foe" and it["level"] >= LEAST_LEVEL}
        ours = lambda agent, one: agent in visit.party or one not in (None, -1) and side[one] in ("spirit", "minion")
        visit.hits.sort(key=lambda hit: hit[0])
        fights = []
        for at, who, _, by, agent, part, _ in visit.hits:
            if who in foes and part < 0 and ours(agent, by):
                if not fights or at - fights[-1]["end"] > PAUSE:
                    fights.append({"begins": at, "foes": {}})
                fights[-1]["end"] = at
                fights[-1]["foes"].setdefault(who, at)
        def health(one):
            usual = HEALTH_OF_BOSS if visit.seen[one].get("boss") else HEALTH
            return visit.health.get(one) or usual
        for index, fight in enumerate(fights):
            # Those before belong to the fight before
            last = fights[index - 1]["end"] + AFTER if index else 0
            begins, ends = max(fight["begins"] - BEFORE, last), fight["end"] + AFTER
            begun = fight["foes"]
            did = collections.defaultdict(lambda: [0.0] * 3)
            for at, who in visit.acts:
                if begins <= at <= ends and who in begun:
                    begun[who] = min(begun[who], at)
            for at, who, agent, by, _, part, points in visit.hits:
                if not begins <= at <= ends or by not in begun or who == by:
                    continue
                begun[by] = min(begun[by], at)
                if who in foes and part > 0:
                    did[by][0] += part * health(who)
                elif part < 0 and (agent in visit.party or ours(agent, who)):
                    lost = -(points if points is not None else part * HEALTH_OF_PARTY)
                    did[by][1 if agent in visit.party else 2] += lost
            for who, since in begun.items():
                until = min(visit.dead.get(who, ends), ends)
                if until <= since:
                    continue
                model = visit.seen[who]["model"]
                kinds[model] = (visit.seen[who]["profession"], bool(visit.seen[who].get("boss")))
                found[model][0] += (until - since) / 1_000
                for place, points in enumerate(did[who]):
                    found[model][place + 1] += points
    return dict(found), kinds


def main(folder):
    paths = glob.glob(os.path.join(glob.escape(folder), "*.jsonl")) + glob.glob(os.path.join(glob.escape(folder), "*.jsonl.gz"))
    paths.sort(key=os.path.getsize, reverse=True)
    models, usual, kinds = (collections.defaultdict(lambda: [0.0] * 4), collections.defaultdict(lambda: [0.0] * 4), {})
    with multiprocessing.Pool() as pool:
        for found, of in pool.imap_unordered(sums, paths):
            kinds.update(of)
            for model, values in found.items():
                for place, value in enumerate(values):
                    models[model][place] += value
    for model, values in models.items():
        for place, value in enumerate(values):
            usual[kinds[model]][place] += value
    out = [HEAD]
    for (profession, is_boss), (seconds, *did) in sorted(usual.items()):
        rates = " ".join(f"{it / seconds:.0f}" for it in did)
        out.append(f"0 {profession}{' boss' if is_boss else ''} {rates}\n")
    for model, (seconds, *did) in sorted(models.items()):
        of, *as_usual = usual[kinds[model]]
        rates = [(it + USUAL * one / of) / (seconds + USUAL) for it, one in zip(did, as_usual)]
        out.append(f"{model} {' '.join(f'{it:.0f}' for it in rates)}\n")
    sys.stdout.write("".join(out))


if __name__ == "__main__":
    main(sys.argv[1])
