// A way that somebody has drawn, as the page of a route shows it.

import type { Game } from "../build-editor/numbers";
import { aboutOf, signOf, titleOf } from "../route-planner/words";
import type { Way } from "../route-planner/way";
import type { ShownLeg } from "./legs";
import { placed } from "./routes";

export function legsOfWay(game: Game, way: Way, start: string | null): ShownLeg[] {
  const steps = way.steps.map((step, at) => ({ name: titleOf(step, at === 0, start), about: aboutOf(game, way.team, step), sign: signOf(step), parts: step.parts.flatMap(placed) }));
  return [
    { map: way.from, town: true, steps: [] },
    { map: way.map, town: false, steps },
  ];
}
