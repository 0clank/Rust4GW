// A flight along a way that somebody can begin on the map where the way is drawn.

import "./style.css";
import { useEffect, useState, type ReactNode } from "react";
import type { Opened } from "../deep/use";
import type { Point } from "../route-planner/way";
import type { Group } from "../site/data";
import { loadGroups } from "../site/load";
import { Sign } from "../site/ui";
import { count } from "../site/words";
import { FilmBar, useFlight } from "./film";
import type { Stop } from "./flight";

interface Along {
  map: number;
  /** The parts of the way. Between two of them the game takes the player from one place to the next. */
  lines: readonly (readonly Point[])[];
  /** In the order of the way, and told while the camera flies past. */
  stops?: readonly Stop[];
  /** What stands beside the way, in any order. */
  beside?: readonly Stop[];
}

/** What a `Board` or a `Turnable` needs for it: `over` goes into its corner for buttons. */
interface OnBoard {
  isDeep: true | undefined;
  opened: (view: Opened | null) => void;
  over: ReactNode;
}

/** A shorter way is seen at one look. */
const LEAST = 3_000;
/** Two places that are so close to each other are one. */
const SAME = 400;
const NONE: Omit<Required<Along>, "map"> = { lines: [], stops: [], beside: [] };

/** The groups with a boss, of whom nothing else is told. */
export function bossesBeside(groups: readonly Group[], told: readonly Stop[]): Stop[] {
  return groups.flatMap(({ x, y, foes }): Stop[] => {
    const bosses = foes.filter((it) => it.boss).map((it) => it.name);
    if (bosses.length === 0 || told.some(({ at }) => Math.hypot(at[0] - x, at[1] - y) < SAME)) return [];
    const others = Math.round(foes.filter((it) => !it.boss).reduce((sum, it) => sum + it.count, 0));
    return [{ is: "boss", at: [x, y], title: bosses.join(" and "), ...(others > 0 ? { text: `With ${count(others, "other foe")}.` } : {}) }];
  });
}

const lengthOf = (lines: Along["lines"]) => lines.reduce((sum, line) => sum + line.slice(1).reduce((all, [x, y], at) => all + Math.hypot(x - line[at]![0], y - line[at]![1]), 0), 0);

/** `of` is `null` if there is nothing to fly along. Another `key` ends the flight, such as when the way was changed. */
export function useAlong(of: Along | null, key?: unknown): OnBoard {
  const [view, setView] = useState<Opened | null>(null);
  const [isWanted, want] = useState(false);
  /** As it was when somebody pressed the button, with the bosses of the map. */
  const [taken, take] = useState(NONE);
  const pilot = useFlight(isWanted ? view : null, "route", taken.lines, taken.stops, taken.beside);
  useEffect(() => pilot?.toggle(), [pilot]);
  const end = () => {
    want(false);
    take(NONE);
  };
  useEffect(end, [key]);
  const begin = () => {
    want(true);
    const { map, lines, stops = [], beside = [] } = of!;
    // Of most maps nobody has recorded the foes
    const groups = loadGroups(map).catch(() => []);
    void groups.then((all) => take({ lines, stops: stops.map((it) => ({ ...it, isBrief: true })), beside: [...beside, ...bossesBeside(all, beside)] }));
  };
  const canFly = of !== null && lengthOf(of.lines) >= LEAST;
  return {
    isDeep: isWanted || undefined,
    opened: (it) => {
      setView(it);
      if (!it) end();
    },
    over: pilot ? (
      <FilmBar pilot={pilot} close={end} />
    ) : (
      canFly && (
        <button type="button" className="fly" onClick={begin} disabled={isWanted}>
          <Sign of="play" size={14} />
          Fly along the way
        </button>
      )
    ),
  };
}
