import { slugOf, type MapOf } from "../site/data";
import { placeOf } from "../today/places";
import { ROTATIONS } from "../today/rotation";

/** The maps that one can vanquish, by their numbers, with what site/owned.ts calls each of them once somebody has done it. */
export const vanquishOf = (maps: readonly MapOf[]): Map<number, string> =>
  new Map(
    ROTATIONS.vanquish.names.flatMap((name) => {
      const { map } = placeOf("vanquish", name, maps, { foes: [], places: [] });
      return map ? [[map.id, slugOf(name)] as const] : [];
    }),
  );
