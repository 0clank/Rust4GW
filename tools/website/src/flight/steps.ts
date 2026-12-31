// What our bots do on their way, as stops of a flight along it.

import type { RouteStep } from "../community/routes.ts";
import type { Point } from "../route-planner/way.ts";
import type { Stop, StopKind } from "./flight.ts";

/** Such a step is about the way to a place, and is told at its beginning. */
const GOES = /^(Bonus: )?(to|into|through|back|up to|behind|over|with|bring|escape|leaving|way|go|the heroes go)\b/i;
const KINDS: [StopKind, RegExp][] = [
  ["boss", /^(Bonus: )?(kill|defeat|destroy)\b/i],
  ["danger", /\b(guard|protect|hold|defend|secure)\b/i],
  ["door", /\b(gate|door|lever|bridge|drawbridge)\b/i],
];
/** What happens within so many units is one stop. */
const SAME = 300;

const isNear = (a: Point, b: Point) => Math.hypot(a[0] - b[0], a[1] - b[1]) <= SAME;

/** The ways that people share have no names for their steps. */
type Named = Pick<RouteStep, "parts"> & Partial<Pick<RouteStep, "name">>;

function kindOf({ name = "", parts }: Named): StopKind {
  if (parts.some((it) => it.do === "talk")) return "ally";
  return KINDS.find(([, words]) => words.test(name))?.[0] ?? "task";
}

/** The steps of our bot as stops. `before` is told at the start. */
export function stopsOf(steps: readonly Named[], start: Point, before: string[] = []): Stop[] {
  const all: Stop[] = [];
  const told = new Set<string>();
  let here = start;
  for (const name of before) all.push({ is: "start", at: start, title: name });
  for (const step of steps) {
    const places = step.parts.flatMap((it) => it.points);
    const there = places.at(-1) ?? here;
    const { name } = step;
    if (name) {
      const last = all.at(-1);
      if (GOES.test(name)) all.push({ is: kindOf(step), at: here, title: name, isBrief: true });
      // Such as talking to somebody and then taking something there
      else if (last && !last.isBrief && isNear(last.at, there)) {
        if (last.title !== name) last.text = last.text ? `${last.text} ${name}.` : `${name}.`;
      }
      // The same once more is only told on the way
      else all.push({ is: kindOf(step), at: there, title: name, ...(told.has(name) ? { isBrief: true } : {}) });
      told.add(name);
    }
    here = there;
  }
  return all;
}
