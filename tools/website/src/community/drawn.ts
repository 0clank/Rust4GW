// A way that somebody has drawn, as the page of a route shows it.

import type { Game } from "../build-editor/numbers";
import { aboutOf, signOf, titleOf } from "../route-planner/words";
import { legsOf, type Way } from "../route-planner/way";
import type { ShownLeg } from "./legs";
import type { PlaceOf } from "./places";
import { placed } from "./routes";

export function legsOfWay(game: Game, way: Way, placeOf: PlaceOf): ShownLeg[] {
  const nameOf = (map: number) => placeOf(map).name;
  const legs = legsOf(way).map(({ map, steps }, leg, all) => {
    const from = leg > 0 ? nameOf(all[leg - 1]!.map) : placeOf(way.from, true).name;
    return { map, town: false, steps: steps.map((step, at) => ({ name: titleOf(step, at === 0 ? from : null, nameOf), about: aboutOf(game, way.team, step), sign: signOf(step), parts: step.parts.flatMap(placed) })) };
  });
  return [{ map: way.from, town: true, steps: [] }, ...legs];
}
