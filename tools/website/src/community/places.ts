// The maps of a route. Some of them nobody has recorded, and outposts have a list of their own.

import { OUTPOSTS } from "../map-viewer/outposts";
import type { MapOf } from "../site/data";
import { linkTo, nameOfMap } from "../site/now";
import type { Unseen } from "./routes";

export interface PlaceOfRoute {
  name: string;
  region: string | null;
  campaign: string | null;
  /** The map viewer, if it has this map. */
  link: string | null;
  hasGround: boolean;
}

export type PlaceOf = (map: number, isTown?: boolean) => PlaceOfRoute;

export function placesFrom(maps: readonly MapOf[], unseen: Unseen): PlaceOf {
  const known = new Map(maps.map((it) => [it.id, it]));
  return (id, isTown = false) => {
    const map = known.get(id);
    const outpost = OUTPOSTS.get(id);
    const { region = null, campaign = null } = map ?? outpost ?? unseen[id] ?? {};
    // A mission has the number of its outpost
    const name = map && !(isTown && outpost) ? nameOfMap(map) : (outpost?.name ?? unseen[id]?.name ?? `Map ${id}`);
    return { name, region, campaign, link: map ? linkTo("map-viewer", null, { map: map.slug }) : null, hasGround: map?.hasGround ?? false };
  };
}
