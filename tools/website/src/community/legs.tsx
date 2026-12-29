// A route map by map: where it goes on the ground, what happens there, and what is done before the first run and between two of them.

import { useRef, useState, type ReactNode } from "react";
import { useOutline } from "../database/details";
import type { Point } from "../route-planner/way";
import { Sign, useSeen } from "../site/ui";
import type { Glyph } from "../site/glyphs";
import { count } from "../site/words";
import type { PlaceOf, PlaceOfRoute } from "./places";
import { lineOf, type BotRoute, type RouteDoing, type RouteLeg, type RouteStep } from "./routes";

const DOING: Record<RouteDoing, { name: string; sign: Glyph }> = {
  walk: { name: "Walk", sign: "route" },
  fight: { name: "Fight on the way", sign: "swords" },
  pull: { name: "Pull the foes", sign: "pull" },
  among: { name: "Go among the foes", sign: "swords" },
  talk: { name: "Talk to somebody", sign: "user" },
  use: { name: "Use something there", sign: "hand" },
  exit: { name: "Go through the exit", sign: "right" },
  stay: { name: "The heroes stay behind", sign: "flag" },
};
/** What a step is for, if it does several things: the first of these that it does. */
const FIRST: RouteDoing[] = ["fight", "pull", "among", "talk", "use", "exit", "walk", "stay"];
const mainOf = ({ parts }: RouteStep) => FIRST.find((it) => parts.some((part) => part.do === it)) ?? "walk";

/** One without a name is called after all that it does: "Walk, pull the foes". */
function titleOf({ name, parts }: RouteStep): string {
  if (name) return name;
  const all = [...new Set(parts.map((it) => it.do))].map((it) => DOING[it].name).join(", ");
  return all.charAt(0) + all.slice(1).toLowerCase();
}

/** A step as it is shown. `about` says more than its places do. */
export type ShownStep = RouteStep & { about?: string; sign?: Glyph };
export type ShownLeg = Omit<RouteLeg, "steps"> & { steps: ShownStep[] };

/** More steps than this are behind a button. */
const MOST_STEPS = 8;
/** More pins than this hide the way. */
const MOST_PINS = 30;

export function Legs({ legs, first, again, placeOf }: Pick<BotRoute, "first" | "again"> & { legs: readonly ShownLeg[]; placeOf: PlaceOf }) {
  const back = again === null ? null : legs[again];
  /** The first one without ground says so for all others. */
  const bare = legs.findIndex((it) => hasPicture(it, placeOf(it.map)) && !placeOf(it.map).hasGround);
  return (
    <>
      {first && (
        <p className="route-turn">
          <Sign of="swap" size={18} />
          <span>
            <b>Once before the first run:</b> go out into {placeOf(first.map).name} and straight back in. Whoever resigns comes back to the exit that was used last, so from then on every run begins right at it.
          </span>
        </p>
      )}
      <ol className="legs">
        {legs.map((leg, at) => (
          <Leg key={at} leg={leg} number={at + 1} place={placeOf(leg.map, leg.town)} saysBare={at === bare} />
        ))}
      </ol>
      {back && again !== null && again > 0 && (
        <p className="route-turn">
          <Sign of="swap" size={18} />
          <span>
            <b>Between two runs:</b> {again === legs.length - 1 ? "stay on" : "go on again with"} {placeOf(back.map).name} ({again + 1}), without the way there from the outpost.
          </span>
        </p>
      )}
    </>
  );
}

/** A short line without anything around it says nothing. */
const hasPicture = ({ town, steps }: ShownLeg, { hasGround }: PlaceOfRoute) => !town && steps.flatMap((it) => it.parts.flatMap((part) => part.points)).length >= (hasGround ? 1 : 3);

function Leg({ leg, number, place, saysBare }: { leg: ShownLeg; number: number; place: PlaceOfRoute; saysBare: boolean }) {
  const [isOpen, setOpen] = useState(false);
  const { steps } = leg;
  const shown = isOpen || steps.length <= MOST_STEPS + 2 ? steps : steps.slice(0, MOST_STEPS);
  return (
    <li>
      <h2>
        <i>{number}</i>
        {place.link ? <a href={place.link}>{place.name}</a> : place.name}
        {leg.town && <small>outpost</small>}
      </h2>
      {hasPicture(leg, place) && <Picture map={leg.map} hasGround={place.hasGround} steps={steps} label={`The way on ${place.name}`} />}
      {saysBare && <p className="quiet leg-bare">Nobody has recorded the ground of this map yet, so there is only the way.</p>}
      {steps.length > 0 && (
        <ol className="leg-steps">
          {shown.map((step, at) => (
            <li key={at}>
              <Sign of={step.sign ?? DOING[mainOf(step)].sign} size={16} />
              <span>
                {titleOf(step)}
                {step.about && <small>{step.about}</small>}
              </span>
            </li>
          ))}
          {shown.length < steps.length && (
            <li>
              <button type="button" className="ghost" onClick={() => setOpen(true)}>
                Show all {count(steps.length, "step")}
              </button>
            </li>
          )}
        </ol>
      )}
    </li>
  );
}

/** So much of the map is seen beside the way. */
const BESIDE = 1_500;
/** The picture is at most so many times wider than high, and the other way around. */
const NARROW = 2.2;

const middle = (a: number, b: number) => (a + b) / 2;

/** The part of the map with the way on it. */
export function frameOf(points: readonly Point[]): { west: number; north: number; width: number; height: number } {
  const [xs, ys] = [points.map(([x]) => x), points.map(([, y]) => y)];
  const [west, east, south, north] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const [ownWidth, ownHeight] = [east - west + 2 * BESIDE, north - south + 2 * BESIDE];
  const width = Math.max(ownWidth, ownHeight / NARROW);
  const height = Math.max(ownHeight, width / NARROW);
  return { west: middle(west, east) - width / 2, north: middle(south, north) + height / 2, width, height };
}

/** The ground with the way on it, and a pin for each place where more is done than to walk. `children` are between the two, in the X and Y of the map. */
export function Picture({ map, hasGround, steps, label, children }: { map: number; hasGround: boolean; steps: readonly Pick<RouteStep, "parts">[]; label: string; children?: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const ground = useOutline(map, useSeen(box) && hasGround);
  const line = lineOf(steps);
  const parts = steps.flatMap((it) => it.parts);
  const all = parts.flatMap((it) => it.points);
  const { west, north, width, height } = frameOf(all);
  const unit = Math.max(width, height) / 100;
  const pins = parts.filter((it) => it.do !== "walk" && it.do !== "exit").flatMap((it) => it.points.map((at) => ({ at, do: it.do })));
  const isMany = pins.length > MOST_PINS;
  const [begin, end] = [line[0], line.at(-1)];
  return (
    <div ref={box} className="leg-picture">
      <svg viewBox={`${west} ${-north} ${width} ${height}`} role="img" aria-label={label}>
        <g transform="scale(1 -1)">
          {ground && <path className="ground" d={ground.path} />}
          {children}
          <polyline className="way" points={line.map((it) => it.join(" ")).join(" ")} />
          {pins.map(({ at: [x, y], do: what }, at) => (
            <circle key={at} className={`pin is-${what}`} cx={x} cy={y} r={isMany ? unit * 0.7 : unit * 1.2}>
              <title>{DOING[what].name}</title>
            </circle>
          ))}
          {begin && <rect className="begin" x={begin[0] - unit} y={begin[1] - unit} width={2 * unit} height={2 * unit} />}
          {end && line.length > 1 && <circle className="end" cx={end[0]} cy={end[1]} r={unit} />}
        </g>
      </svg>
    </div>
  );
}
