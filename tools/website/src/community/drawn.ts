// A way that somebody has drawn, as the page of a route shows it.

import type { Game } from "../build-editor/numbers";
import { aboutOf, signOf, titleOf } from "../route-planner/words";
import type { Part, Way } from "../route-planner/way";
import type { ShownLeg } from "./legs";
import type { RouteStep } from "./routes";

/** What happens wherever the player is has no place of its own. */
function placed(part: Part): RouteStep["parts"] {
  switch (part.do) {
    case "walk":
      return [{ do: "walk", points: part.points }];
    case "pull":
    case "among":
    case "fight":
    case "stay":
      return [{ do: part.do, points: [part.at] }];
    default:
      return [];
  }
}

export function legsOfWay(game: Game, way: Way, start: string | null): ShownLeg[] {
  const steps = way.steps.map((step, at) => ({ name: titleOf(step, at === 0, start), about: aboutOf(game, way.team, step), sign: signOf(step), parts: step.parts.flatMap(placed) }));
  return [
    { map: way.from, town: true, steps: [] },
    { map: way.map, town: false, steps },
  ];
}
