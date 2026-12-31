// The 3D of a map part: its land and its program are only loaded when somebody wants to see it.

import { useEffect, useState, type RefObject } from "react";
import type { Aim } from "../cinema/director";
import type { Land, Within } from "../cinema/land";
import type { DeepView } from "./view";
import type { LandKey } from "./lands";

export interface LandOf {
  map: LandKey;
  /** The ground of the same map from above, as paths of an SVG. Only in there it looks as if one can walk: the rest is behind an exit. */
  within?: readonly Within[] | undefined;
}

/** Leads the camera, such as along a way. Each picture asks it. */
export interface Pilot {
  /** Where to look at, with the time of `requestAnimationFrame`. */
  at: (time: number) => Aim;
  /** The visitor has moved the map, and leads it from now on. */
  taken?: () => void;
}

export interface Opened {
  land: Land;
  /** `null` gives the map back to the visitor. */
  lead: (pilot: Pilot | null) => void;
}

/** Browsers only draw so many in 3D at once, and take the oldest one away without a word. */
const MOST = 4;
const open: (() => void)[] = [];

interface Deep {
  view: DeepView | null;
  /** What the visitor should know about it. */
  says: string | null;
}
const FLAT: Deep = { view: null, says: null };

/** `holder` gets the canvas. `close` is told when there are too many maps in 3D on the page. */
export function useDeep(land: LandOf | null, holder: RefObject<HTMLElement | null>, close: () => void): Deep {
  const [deep, setDeep] = useState<Deep>(FLAT);
  const map = land?.map ?? null;
  useEffect(() => {
    if (map === null) return;
    let isGone = false;
    let view: DeepView | null = null;
    const start = async () => {
      setDeep({ view: null, says: "Loading the land…" });
      const [{ loadLand }, { DeepView }] = await Promise.all([import("./lands"), import("./view")]);
      const own = await loadLand(map, ({ done, total }) => !isGone && total && setDeep({ view: null, says: `Loading the land… ${Math.round((100 * done) / total)}%` }));
      if (isGone) return;
      if (land?.within) own.within = land.within;
      view = new DeepView(holder.current!, own);
      setDeep({ view, says: null });
    };
    start().catch((error: unknown) => {
      if (!isGone) setDeep({ view: null, says: `There is no 3D here: ${error instanceof Error ? error.message : String(error)}` });
    });
    open.push(close);
    if (open.length > MOST) open.shift()!();
    return () => {
      isGone = true;
      const place = open.indexOf(close);
      if (place >= 0) open.splice(place, 1);
      view?.close();
      setDeep(FLAT);
    };
  }, [map]);
  return deep;
}
