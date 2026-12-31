// Which maps to go to for all elite skills that somebody wants: as few as possible.

/** A map where something is, and how much worse than others it is to get it there: 0 if it is always there. */
export interface Offer {
  map: number;
  cost: number;
}

/** Up to so many wants all ways are tried. */
const MOST_EXACT = 9;

interface Way {
  maps: number[];
  cost: number;
}

/** What the wants cost with these maps, each at its best one, or `null` if one cannot be had. */
function costOf(wanted: readonly (readonly Offer[])[], maps: ReadonlySet<number>): number | null {
  let sum = 0;
  for (const offers of wanted) {
    const costs = offers.filter((it) => maps.has(it.map)).map((it) => it.cost);
    if (costs.length === 0) return null;
    sum += Math.min(...costs);
  }
  return sum;
}

const isBetter = (a: Way, b: Way) => a.maps.length < b.maps.length || (a.maps.length === b.maps.length && a.cost < b.cost);

/** Always the map with the most of what is still missing. It is a good way, but not always the best one. */
function greedy(wanted: readonly (readonly Offer[])[]): Way {
  const maps: number[] = [];
  let missing = [...wanted];
  while (missing.length > 0) {
    const worth = new Map<number, { count: number; cost: number }>();
    for (const offers of missing) {
      for (const { map, cost } of offers) {
        const it = worth.get(map) ?? { count: 0, cost: 0 };
        worth.set(map, { count: it.count + 1, cost: it.cost + cost });
      }
    }
    const [best] = [...worth].sort(([a, one], [b, other]) => other.count - one.count || one.cost - other.cost || a - b)[0]!;
    maps.push(best);
    missing = missing.filter((offers) => !offers.some((it) => it.map === best));
  }
  return { maps, cost: costOf(wanted, new Set(maps)) ?? 0 };
}

/** The maps to go to. What is nowhere is left out. */
export function shortestTour(all: readonly (readonly Offer[])[]): number[] {
  const wanted = all.filter((it) => it.length > 0);
  let best = greedy(wanted);
  if (wanted.length > MOST_EXACT) return best.maps;
  const search = (maps: number[]) => {
    const chosen = new Set(maps);
    const missing = wanted.filter((offers) => !offers.some((it) => chosen.has(it.map)));
    if (missing.length === 0) {
      const way = { maps, cost: costOf(wanted, chosen)! };
      if (isBetter(way, best)) best = way;
      return;
    }
    if (maps.length >= best.maps.length) return;
    // The one with the fewest places decides the most
    const next = missing.reduce((a, b) => (b.length < a.length ? b : a));
    for (const map of new Set(next.map((it) => it.map))) search([...maps, map]);
  };
  search([]);
  return best.maps;
}

export interface Stop<T> {
  map: number;
  wants: T[];
}

/** The shortest tour, with what to get on each map. What is on several of them is where it costs the least, and the map with the most comes first. */
export function stopsOf<T>(all: readonly T[], offersOf: (one: T) => readonly Offer[]): Stop<T>[] {
  const maps = new Set(shortestTour(all.map(offersOf)));
  const stops = new Map<number, Stop<T>>();
  for (const want of all) {
    const [best] = offersOf(want)
      .filter((it) => maps.has(it.map))
      .sort((a, b) => a.cost - b.cost);
    if (!best) continue;
    const stop = stops.get(best.map) ?? { map: best.map, wants: [] };
    stop.wants.push(want);
    stops.set(best.map, stop);
  }
  return [...stops.values()].sort((a, b) => b.wants.length - a.wants.length);
}
