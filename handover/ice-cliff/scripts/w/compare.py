"""Compares a recording with simulated runs of `mcp simulate MAP --events FOLDER --team RECORDING`.

python3 -I compare.py RECORDING.jsonl FOLDER [--details]

Both are brought into the same form first, so each number is counted in the same way on both sides.
A fight ends after 8 seconds without a hit. Agreement is smaller / larger number, 100% is the same.
"""
import collections, concurrent.futures, glob, json, math, os, statistics, sys

CALM = 8000
HITS = ('damage', 'critical', 'armor_ignoring')
SIDES = {'me': 'party', 'hero': 'party', 'foe': 'foe', 'spirit': 'spirit', 'minion': 'minion'}
# Models of spirits. Recordings call those of foes foes
SPIRITS = {*range(4260, 4300), 5774}
# Allies who are not in the party are left out, as in recordings, where they are NPCs
SIM_SIDES = {'Summoned': None, 'Party': 'party', 'Foe': 'foe', 'Spirit': 'spirit', 'Minion': 'minion', 'SpiritOfFoe': 'foespirit', 'MinionOfFoe': 'foespirit'}


class Run:
    """hurt: (t, target, by, points). Agents are (number, times seen): the game uses numbers again."""

    def __init__(self):
        self.side, self.model, self.level, self.first = {}, {}, {}, {}
        self.hurt, self.died, self.skill, self.attack = [], [], [], []
        self.player = None
        # Of a recording that ended before the map was cleared: how many foes were dead by then
        self.stopped_after = None


def side_of(seen):
    side = SIDES.get(seen['side'])
    return 'foespirit' if side == 'foe' and seen['model'] in SPIRITS else side


def usual_health(side, level):
    """Of those whose health was never read. As others of that level had it: spirits 395 at 13, 459 at 14 and 492 at 15, bone
    fiends 600 at 21, and foes 20 for each level and 80 more."""
    level = level or 20
    if side == 'spirit':
        return 33 * level - 3 if level > 1 else 20
    points = 80 + 20 * level
    return points * 1.2 if side == 'minion' else points


PROTECTING = (4274, 4275, 4268)


def health_of_spirit(model, level, party):
    """20 for each level and 4% more for each rank of Spawning Power of whoever made it. Recordings have the ranks as they were at
    that moment, with consumables: the player's went from 13 to 16 with them, and the player's spirits of level 15 had 492, which
    is rank 16. The game only tells the health of the player's own ones. Without a number, a Signet of Spirits or Bloodsong of
    level 13 is a hero's."""
    def ranks(skills):
        makers = [it for it in party if it['member'] and set(skills) & set(it['skill_names'])]
        return max((it['with_runes'].get('Spawning Power', 0) for it in makers), default=0)
    if model in PROTECTING:
        rank = ranks(['Shelter', 'Union', 'Displacement'])
    elif model == 4271:
        rank = ranks(['Recuperation'])
    elif model in (4269, 5904):
        rank = ranks(['Life', 'Rejuvenation'])
    elif level < 15 and model != 5774:
        rank = ranks(['Signet of Spirits'])
    else:
        rank = 16
    return 20 * level * (100 + 4 * rank) // 100


def usual_of(counts):
    """The least of those that are more than half as frequent as the most frequent one. The others have Endure Pain or the like."""
    most = max(counts.values())
    return min(health for health, count in counts.items() if count * 2 > most)


class Drops:
    """Of a recording that lost the messages of the server on its way there are only the drops of health. So much of the drops
    were hits before that, for each kind: 1.09 of those of foes, whom others healed meanwhile, and 0.05 of a Shelter's, which loses
    health by what it does. Cho's Estate of 24 December is the only one so far."""

    def __init__(self):
        self.health, self.before, self.after, self.since = {}, collections.Counter(), [], None

    def look(self, t, key, kind, health, points):
        old = self.health.get(key)
        self.health[key] = health
        # Less than that are conditions
        if old is None or old - health < 2:
            return
        lost = (old - health) / 100 * points
        if self.since is None:
            self.before[kind] += lost
        else:
            self.after.append((t, key, kind, lost))


def recorded(path):
    run, now, most, by_model = Run(), {}, {}, collections.defaultdict(collections.Counter)
    party = []
    raw, count = [], 0
    drops = Drops()
    started = {}
    for line in open(path):
        o = json.loads(line)
        t, kind = o['t'], o['is']
        if kind == 'seen':
            count += 1
            key = (o['agent'], count)
            old = now.get(o['agent'])
            # The same one comes back into sight
            if old and run.model[old] == o['model'] and run.side[old] == side_of(o) and old not in run.dead:
                continue
            now[o['agent']] = key
            most.pop(o['agent'], None)
            run.side[key], run.model[key], run.level[key] = side_of(o), o['model'], o.get('level')
            if o['side'] == 'me':
                run.player = key
        elif kind == 'party':
            party = o['members'] or party
        elif kind == 'start':
            run.dead = set()
        elif kind == 'vanquish':
            run.stopped_after = o['killed'] if o['left'] else None
        elif kind == 'message' and 'hits are only seen by the health' in o['text']:
            drops.since = t
        elif kind == 'places':
            for it in o['all']:
                key = now.get(it['a'])
                if key and 'hp' in it and run.side[key]:
                    side, model, level = run.side[key], run.model[key], run.level[key]
                    points = most.get(it['a'])
                    if points is None and side == 'spirit':
                        points = health_of_spirit(model, level, party)
                    points = points or usual_health(side, level)
                    drops.look(t, key, (side, model if side == 'spirit' else None), it['hp'], points)
        elif kind == 'stats' and o.get('max_health'):
            most[o['agent']] = o['max_health']
            key = now.get(o['agent'])
            if key:
                by_model[(run.side[key], run.model[key], run.level[key])][o['max_health']] += 1
        elif kind == 'hit' and o['name'] in HITS and o['part'] < 0:
            a, b = now.get(o['agent']), now.get(o.get('by'))
            if a and b and a != b:
                raw.append((t - o.get('ago', 0), a, b, o['part'], most.get(o['agent']), party))
        elif kind == 'died' and o['agent'] in now:
            key = now[o['agent']]
            # The party comes back to life, and each death counts
            if key not in run.dead or run.side[key] == 'party':
                run.dead.add(key)
                run.died.append((t, key))
        elif kind == 'casts' and o['agent'] in now:
            run.skill.append((t, now[o['agent']], o.get('name') or str(o['skill'])))
        elif kind == 'told' and o.get('name') == 'attack_started' and o['agent'] in now:
            run.attack.append((t - o.get('ago', 0), now[o['agent']], now.get(o.get('target'))))
    for t, a, b, part, points, party in raw:
        if points is None:
            usual = by_model.get((run.side[a], run.model[a], run.level[a]))
            if run.side[a] == 'spirit':
                run.hurt.append((t, a, b, -part * health_of_spirit(run.model[a], run.level[a], party)))
                continue
            points = usual_of(usual) if usual else usual_health(run.side[a], run.level[a])
        run.hurt.append((t, a, b, -part * points))
    if drops.since is not None:
        add_drops(run, drops)
    run.hurt.sort(key=lambda it: it[0])
    return run


def add_drops(run, drops):
    """By somebody of the other side, because nothing tells by whom."""
    def is_foe(key):
        return run.side.get(key) in ('foe', 'foespirit')
    hits = collections.Counter()
    for _, a, b, points in run.hurt:
        if run.side.get(b) and is_foe(a) != is_foe(b):
            hits[(run.side[a], run.model[a] if run.side[a] == 'spirit' else None)] += points
    unknown = ('unknown', 0)
    run.side[unknown] = 'foe'
    for t, key, kind, lost in drops.after:
        part = hits[kind] / drops.before[kind] if drops.before[kind] else 1
        run.hurt.append((t, key, run.player if is_foe(key) else unknown, lost * part))


# Recordings only have those near the player
SEEN = 5000


def simulated(path):
    run, begins, places = Run(), False, {}

    def is_seen(who):
        one, player = places.get(who), places.get(run.player)
        # Runs only list places near the player, so somebody without a new one is far away
        return bool(one and player) and t - one[2] < 3000 and math.dist(one[:2], player[:2]) <= SEEN
    for line in open(path):
        o = json.loads(line)
        t, kind = o['t'], o['is']
        if kind == 'seen':
            key = o['agent']
            run.side[key], run.model[key], run.level[key] = SIM_SIDES[o['side']], o['model'], o['level']
            if key == 1:
                run.player = key
        elif kind == 'hurt' and o['by'] != o['target']:
            # Recordings have the whole hit, also what is more than the target had left
            run.hurt.append((t, o['target'], o['by'], o.get('dealt', o['points'])))
        elif kind == 'died':
            run.died.append((t, o['agent']))
        elif kind == 'places':
            places.update((it['a'], (it['x'], it['y'], t)) for it in o['all'])
        elif kind == 'begins':
            begins = True
            if is_seen(o['by']):
                run.skill.append((t, o['by'], o['name']))
        elif kind == 'skill' and not begins and is_seen(o['by']):
            # Runs of older versions have only those that were not stopped
            run.skill.append((t, o['by'], o['name']))
        elif kind == 'attack' and is_seen(o['by']):
            run.attack.append((t, o['by'], o['target']))
    return run


def until(run, kills):
    """Only what happened until so many foes were dead, to compare it with a recording that ended there: Kinya Province of 24
    December, where 8 were left."""
    dead = set()
    for t, key in run.died:
        if run.side.get(key) == 'foe':
            dead.add(key)
        if len(dead) >= kills:
            run.hurt = [it for it in run.hurt if it[0] <= t]
            run.died = [it for it in run.died if it[0] <= t]
            run.skill = [it for it in run.skill if it[0] <= t]
            run.attack = [it for it in run.attack if it[0] <= t]
            break
    return run


def numbers(run):
    """What is compared. Only hits between the two sides count."""
    def of_foes(key):
        return run.side.get(key) in ('foe', 'foespirit')
    lost, dealt, seconds = collections.Counter(), 0.0, set()
    by_model = collections.defaultdict(lambda: [0, 0.0])
    fights, first, begin, last = 0, {}, None, None
    in_fights = 0
    for t, target, by, points in run.hurt:
        side = run.side.get(target)
        if side is None or run.side.get(by) is None or of_foes(target) == of_foes(by):
            continue
        if last is None or t - last > CALM:
            in_fights += (last - begin) if last is not None else 0
            begin, fights = t, fights + 1
        last = t
        if side == 'foe':
            dealt += points
            seconds.add(t // 1000)
            first.setdefault(target, t)
        elif side != 'foespirit':
            lost[side] += points
            hits = by_model[(run.model.get(by), run.level.get(by))]
            hits[0] += 1
            hits[1] += points
    in_fights += (last - begin) if last is not None else 0
    lives = [t - first[key] for t, key in run.died if key in first]
    # For how long foes were busy with the party: from the first hit on or by one to its death
    skills = collections.Counter()
    for _, key, name in run.skill:
        side = run.side.get(key)
        if side in ('foe', 'party'):
            skills[(side, name)] += 1
    attacks = collections.Counter(run.side.get(key) for _, key, _ in run.attack)
    # Some are resurrected and die again, as 19 in the recording of Sunjiang District, but the game counts each foe once
    kills = len({key for _, key in run.died if key in first and run.side.get(key) == 'foe'})
    return {
        'fights': fights,
        'foes killed': kills,
        'seconds in fights': in_fights / 1000,
        'party lost': lost['party'],
        'spirits lost': lost['spirit'],
        'minions lost': lost['minion'],
        'damage to foes in a second': dealt / max(1, len(seconds)),
        'usual life of a foe under attack': statistics.median(lives) / 1000 if lives else 0,
        'skills of foes': sum(n for (side, _), n in skills.items() if side == 'foe'),
        'attacks of foes': attacks['foe'],
        'party died': sum(run.side.get(key) == 'party' for _, key in run.died),
        '_stopped_after': run.stopped_after,
        '_skills': skills,
        '_foes': {key: tuple(it) for key, it in by_model.items()},
    }


# These make the agreement. The others are shown to find out why.
SCORED = ['seconds in fights', 'party lost', 'spirits lost', 'minions lost', 'damage to foes in a second']


def agreement(one, other):
    if max(one, other) < 1:
        return None
    return min(one, other) / max(one, other)


def score(one, other):
    all_ = [agreement(one[name], other[name]) for name in SCORED if one[name] > 0 or other[name] > 100]
    return statistics.mean(it for it in all_ if it is not None)


def mean(runs, name):
    return statistics.mean(run[name] for run in runs)


def read_run(path, kills=None):
    run = simulated(path)
    return numbers(until(run, kills) if kills else run)


def compare(recording, folder, details=False):
    real = numbers(recorded(recording))
    files = sorted(glob.glob(os.path.join(folder, '*.jsonl')))
    with concurrent.futures.ProcessPoolExecutor(4) as pool:
        sims = list(pool.map(read_run, files, [real['_stopped_after']] * len(files)))
    average = {name: mean(sims, name) for name in real if not name.startswith('_')}
    print(f'{os.path.basename(recording)}: {len(sims)} runs')
    print(f'  {"":34}{"recorded":>10}{"simulated":>11}{"spread":>8}{"agrees":>8}')
    for name in average:
        spread = statistics.pstdev([run[name] for run in sims])
        same = agreement(real[name], average[name])
        mark = '*' if name in SCORED else ' '
        same = f'{same:8.0%}' if same is not None else ''
        print(f' {mark}{name:34}{real[name]:10.0f}{average[name]:11.0f}{spread:8.0f}{same}')
    # As good as it can get: one simulated run against the average of the others
    best = []
    for place, run in enumerate(sims):
        others = sims[:place] + sims[place + 1:]
        if others:
            rest = {name: mean(others, name) for name in average}
            best.append(score(run, rest))
    result = score(real, average)
    limit = statistics.mean(best) if best else float('nan')
    print(f'  Agreement {result:.1%}. One simulated run agrees {limit:.1%} with the others, so more is luck')
    if details:
        for side in ('foe', 'party'):
            names = {key for run in [real, *sims] for key in run['_skills'] if key[0] == side}
            rows = [(real['_skills'][key], statistics.mean(run['_skills'][key] for run in sims), key[1]) for key in names]
            rows.sort(key=lambda it: -abs(it[0] - it[1]))
            print(f'  Skills of {side}, recorded and simulated, the largest differences first')
            for one, other, name in rows[:25]:
                print(f'    {name:40}{one:6}{other:8.1f}')
        print('  Health taken by each kind of foe: hits and points for each, recorded and simulated')
        keys = {key for run in [real, *sims] for key in run['_foes'] if key[0] is not None}
        rows = []
        for key in keys:
            one = real['_foes'].get(key, (0, 0.0))
            other = [statistics.mean(run['_foes'].get(key, (0, 0.0))[it] for run in sims) for it in (0, 1)]
            rows.append((key, one, other))
        rows.sort(key=lambda it: -abs(it[1][1] - it[2][1]))
        for key, one, other in rows[:25]:
            each = [it[1] / it[0] if it[0] else 0 for it in (one, other)]
            print(f'    {str(key):16}{one[0]:6}{each[0]:8.1f}{one[1]:9.0f}  |{other[0]:8.1f}{each[1]:8.1f}{other[1]:9.0f}')
    return result, limit, real, average


if __name__ == '__main__':
    compare(sys.argv[1], sys.argv[2], '--details' in sys.argv)
