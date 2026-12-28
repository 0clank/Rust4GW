import type { Mode } from "../build-editor/team";
import type { Result } from "../measured/results";
import { slugOf, type MapOf } from "../site/data";
import { linkTo, nameOfMap } from "../site/now";
import { amount } from "../site/words";
import type { Place } from "./leaderboard";
import type { Overall } from "./overall";

/** Of a farm it is the name of the farm, because two farms can be on one map. */
export const slugOfPlace = ({ map, farm }: Pick<Place, "map" | "farm">, maps: readonly MapOf[]): string => (farm ? slugOf(farm) : (maps.find((it) => it.id === map)?.slug ?? String(map)));
export const nameOfPlace = ({ map, farm }: Pick<Place, "map" | "farm">, maps: readonly MapOf[]): string => {
  const found = maps.find((it) => it.id === map);
  return farm ? `${farm}, farm` : found ? nameOfMap(found) : `Map ${map}`;
};
export const linkToPlace = (place: Place, maps: readonly MapOf[], team?: string) => linkTo("leaderboard", slugOfPlace(place, maps), { mode: place.mode, team });

/** The best teams overall are at /leaderboard, all places at /leaderboard/maps, and one of them at /leaderboard/wajjun-bazaar. */
export const ALL_PLACES = "maps";
export const linkToPlaces = (mode?: Mode) => linkTo("leaderboard", ALL_PLACES, { mode });
export const linkToBest = ({ size, isBare, mode }: Overall, team?: string) => linkTo("leaderboard", null, { size: `${size}`, who: isBare ? "heroes" : null, mode, team });

/** "4 mesmers and 2 necromancers", for a team that nobody has given a name. */
function describe(professions: readonly string[]): string {
  const many = [...Map.groupBy(professions, (it) => it)].map(([name, all]) => ({ name, count: all.length })).filter((it) => it.count > 1);
  const most = many.sort((a, b) => b.count - a.count).slice(0, 2);
  return most.length > 0 ? most.map((it) => `${it.count} ${it.name}s`).join(" and ") : "Everybody of another class";
}
export const nameOfTeam = ({ name, members }: { name: string | null; members: readonly { profession: string }[] }) => name ?? describe(members.map((it) => it.profession));
export const sharesOf = ({ cleared, runs }: Pick<Result, "cleared" | "runs">) => `${amount(cleared)} of ${amount(runs)}`;
export const rateOf = ({ cleared, runs }: Pick<Result, "cleared" | "runs">) => (runs === 0 ? 0 : cleared / runs);
/** "0.4", and whole numbers from 10 on. */
export const tenths = (value: number) => (value === 0 || value >= 10 ? amount(Math.round(value)) : value.toFixed(1));
