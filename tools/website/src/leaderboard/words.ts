import type { Rewards } from "../build-editor/facts";
import type { Mode } from "../build-editor/team";
import type { Tally } from "../comments/comments";
import type { Result } from "../measured/results";
import { ANY_MAP } from "../shared/shared";
import { slugOf, type MapOf } from "../site/data";
import { linkTo, nameOfMap } from "../site/now";
import { amount } from "../site/words";
import type { Place } from "./leaderboard";
import type { Overall } from "./overall";

/** Of a farm it is the name of the farm, because two farms can be on one map. */
export const slugOfPlace = ({ map, farm }: Pick<Place, "map" | "farm">, maps: readonly MapOf[]): string => (farm ? slugOf(farm) : (maps.find((it) => it.id === map)?.slug ?? String(map)));
export const nameOfPlace = ({ map, farm }: Pick<Place, "map" | "farm">, maps: readonly MapOf[]): string => {
  const found = maps.find((it) => it.id === map);
  return farm ? `${farm}, farm` : map === ANY_MAP ? "Any map" : found ? nameOfMap(found) : `Map ${map}`;
};
export const linkToPlace = (place: Place, maps: readonly MapOf[], team?: string) => linkTo("leaderboard", slugOfPlace(place, maps), { mode: place.mode, team });

/** The best teams overall are at /leaderboard, all places at /leaderboard/maps, the missions at /leaderboard/missions, and one place at
 * /leaderboard/wajjun-bazaar. */
export const ALL_PLACES = "maps";
export const MISSIONS = "missions";
export const linkToPlaces = (mode?: Mode) => linkTo("leaderboard", ALL_PLACES, { mode });
export const linkToMissions = (mode?: Mode) => linkTo("leaderboard", MISSIONS, { mode });
export const linkToBest = ({ on, size, mode }: Overall, team?: string) => linkTo("leaderboard", on === "missions" ? MISSIONS : null, { size: `${size}`, mode, team });

/** What the game gives for a mission that is won in this time, or `null` if the time does not decide it. */
export function rewardFor(rewards: Rewards, seconds: number): string | null {
  if ("masterAlive" in rewards) return null;
  return seconds < rewards.masterBelow ? "Master’s reward" : seconds < rewards.expertBelow ? "Expert’s reward" : "Standard reward";
}

/** "4 mesmers and 2 necromancers", for a team that nobody has given a name. */
function describe(professions: readonly string[]): string {
  const many = [...Map.groupBy(professions, (it) => it)].map(([name, all]) => ({ name, count: all.length })).filter((it) => it.count > 1);
  const most = many.sort((a, b) => b.count - a.count).slice(0, 2);
  return most.length > 0 ? most.map((it) => `${it.count} ${it.name}s`).join(" and ") : "Everybody of another class";
}
export const nameOfTeam = ({ name, members }: { name: string | null; members: readonly { profession: string }[] }) => name ?? describe(members.map((it) => it.profession));
export const sharesOf = ({ cleared, runs }: Pick<Result, "cleared" | "runs">) => `${amount(cleared)} of ${amount(runs)}`;
export const rateOf = ({ cleared, runs }: Pick<Result, "cleared" | "runs">) => (runs === 0 ? 0 : cleared / runs);
/** For a phone, where there is no room for a column. */
export const saidOf = (said: Tally | undefined): string[] => (said ? [`worked for ${sharesOf({ cleared: said.worked, runs: said.all })} in the game`] : []);
/** "0.4", and whole numbers from 10 on. */
export const tenths = (value: number) => (value === 0 || value >= 10 ? amount(Math.round(value)) : value.toFixed(1));
