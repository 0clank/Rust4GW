// A route map by map: where it goes on the ground, what happens there, and what is done before the first run and between two of them.

import { useMemo, useRef, useState } from "react";
import { useOutline } from "../database/details";
import { useAlong } from "../flight/along";
import { stopsOf } from "../flight/steps";
import type { Point } from "../route-planner/way";
import { Crowds, Turnable, type Crowd, type Place } from "../site/board";
import { outpostGround, type OutpostGround } from "../site/data";
import { Sign, useSeen } from "../site/ui";
import type { Glyph } from "../site/glyphs";
import { count } from "../site/words";
import type { PlaceOf, PlaceOfRoute } from "./places";
import { linesOf, type BotRoute, type OnFoot, type RouteDoing, type RouteLeg, type RouteStep } from "./routes";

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
  const bare = legs.findIndex((it) => hasPicture(it, placeOf(it.map, it.town)) && groundOf(it, placeOf(it.map, it.town).hasGround) === null);
  const nameOf = (leg: ShownLeg | undefined) => leg && placeOf(leg.map, leg.town).name;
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
          <Leg key={at} leg={leg} number={at + 1} place={placeOf(leg.map, leg.town)} from={nameOf(legs[at - 1])} to={nameOf(legs[at + 1])} saysBare={at === bare} />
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

/** The file with the ground that is walked on. `null`: nobody knows it. */
const groundOf = ({ map, walk }: Pick<RouteLeg, "map" | "walk">, hasGround: boolean): number | OutpostGround | null => (walk?.outpost ? outpostGround(map) : hasGround ? map : null);

/** A short line without anything around it says nothing, and one place in an outpost neither. */
export function hasPicture(leg: Pick<RouteLeg, "map" | "town" | "walk"> & OnFoot, { hasGround }: Pick<PlaceOfRoute, "hasGround">): boolean {
  const points = Math.max(linesOf(leg).flat().length, leg.steps.flatMap((it) => it.parts.flatMap((part) => part.points)).length);
  const isKnown = groundOf(leg, hasGround) !== null;
  return leg.town ? isKnown && points > 1 : points >= (isKnown ? 1 : 3);
}

function Leg({ leg, number, place, from, to, saysBare }: { leg: ShownLeg; number: number; place: PlaceOfRoute; from: string | undefined; to: string | undefined; saysBare: boolean }) {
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
      {hasPicture(leg, place) && <Picture {...leg} hasGround={place.hasGround} from={from} to={to} label={`The way on ${place.name}`} />}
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

const NOBODY: readonly Crowd[] = [];

interface OfPicture extends OnFoot {
  map: number;
  hasGround: boolean;
  /** The maps before and after it. */
  from?: string | undefined;
  to?: string | undefined;
  label: string;
  /** Others on the ground. */
  crowds?: readonly Crowd[];
  /** Shows the whole map, and not only what is around the way. */
  isWhole?: boolean;
  /** Whom the way leads to, and where they stand. */
  goal?: Goal | undefined;
}

export interface Goal {
  name: string;
  at: Point;
}

/** Around 0 0, with tips 10 away. */
const STAR = "M0 -10L2.9 -4L9.5 -3.1L4.7 1.5L5.9 8.1L0 5L-5.9 8.1L-4.7 1.5L-9.5 -3.1L-2.9 -4Z";

/** The ground with the way on it, and a pin for each place where more is done than to walk. */
export function Picture({ map, hasGround, steps, walk, from, to, label, crowds = NOBODY, isWhole = false, goal }: OfPicture) {
  const box = useRef<HTMLDivElement>(null);
  const isSeen = useSeen(box);
  const under = groundOf({ map, ...(walk ? { walk } : {}) }, hasGround);
  const ground = useOutline(under ?? map, isSeen && under !== null);
  const lines = useMemo(() => linesOf({ steps, walk }).filter((it) => it.length > 0), [steps, walk]);
  const jumps = useMemo(() => lines.slice(1).map((it, at): Point[] => [lines[at]!.at(-1)!, it[0]!]), [lines]);
  const along = useAlong(under !== null && ground && lines[0] && !walk?.outpost ? { map, lines, stops: stopsOf(steps, lines[0][0]!) } : null);
  const line = lines.flat();
  const parts = steps.flatMap((it) => it.parts);
  const own = [...line, ...parts.flatMap((it) => it.points), ...(goal ? [goal.at] : [])];
  const all = isWhole && ground ? [...own, [ground.west, ground.south] as Point, [ground.east, ground.north] as Point] : own;
  const { west, north, width, height } = frameOf(all);
  const unit = Math.max(width, height) / 100;
  const pins = parts.filter((it) => it.do !== "walk" && it.do !== "exit").flatMap((it) => it.points.map((at) => ({ at, do: it.do })));
  const isMany = pins.length > MOST_PINS;
  const [begin, end] = [line[0], line.at(-1)];
  const still = (
    <svg viewBox={`${west} ${-north} ${width} ${height}`} role="img" aria-label={label}>
      <g transform="scale(1 -1)">
        {ground && <path className="ground" d={ground.path} />}
        {ground?.walked && <path className="ground" d={ground.walked} />}
        <Crowds all={crowds} />
        {jumps.map((it, at) => (
          <polyline key={at} className="way is-jump" points={textOf(it)} />
        ))}
        {lines.map((it, at) => (
          <polyline key={at} className="way" points={textOf(it)} />
        ))}
        {pins.map(({ at: [x, y], do: what }, at) => (
          <circle key={at} className={`pin is-${what}`} cx={x} cy={y} r={isMany ? unit * 0.7 : unit * 1.2}>
            <title>{DOING[what].name}</title>
          </circle>
        ))}
        {begin && <rect className="begin" x={begin[0] - unit} y={begin[1] - unit} width={2 * unit} height={2 * unit} />}
        {end && line.length > 1 && !goal && <circle className="end" cx={end[0]} cy={end[1]} r={unit} />}
        {goal && (
          <path className="goal" d={STAR} transform={`translate(${goal.at.join(" ")}) scale(${unit * 0.28} ${-unit * 0.28})`}>
            <title>{goal.name}</title>
          </path>
        )}
      </g>
    </svg>
  );
  const at = (point: Point, place: Place) => `translate(${place.at(...point).map(Math.round).join(" ")})`;
  const marks = (place: Place) => (
    <>
      {jumps.map((it, index) => (
        <path key={index} className="way is-jump" d={place.line(it)} />
      ))}
      {lines.map((it, index) => (
        <path key={index} className="way" d={place.line(it)} />
      ))}
      {pins.map((it, index) => (
        <circle key={index} className={`pin is-${it.do}`} transform={at(it.at, place)} r={isMany ? 4 : 6} />
      ))}
      {begin && <rect className="begin" transform={at(begin, place)} x={-6} y={-6} width={12} height={12} />}
      {end && line.length > 1 && !goal && <circle className="end" transform={at(end, place)} r={6} />}
      {goal && <path className="goal" d={STAR} transform={`${at(goal.at, place)} scale(1.4)`} />}
    </>
  );
  return (
    <div ref={box} className="leg-picture">
      <Turnable
        label={label}
        area={{ west, north, east: west + width, south: north - height }}
        land={under !== null && ground ? { map: under, within: ground.walked ? [ground.path, ground.walked] : [ground.path] } : undefined}
        crowds={crowds}
        marks={marks}
        {...along}
      >
        {still}
      </Turnable>
      {(goal || (begin && (line.length > 1 || isWhole))) && (
        <p className="leg-ends">
          {begin && (
            <span>
              <Mark of="begin" />
              {walk?.in ? `You come in ${from ? `from ${from}` : "here"}` : "First place"}
            </span>
          )}
          {(line.length > 1 || goal) && (
            <span>
              <Mark of={goal ? "goal" : "end"} />
              {goal?.name ?? (to ? `On to ${to}` : "Last place")}
            </span>
          )}
        </p>
      )}
    </div>
  );
}

const textOf = (line: readonly Point[]) => line.map((it) => it.join(" ")).join(" ");

/** The same as on the picture beside it. */
const Mark = ({ of }: { of: "begin" | "end" | "goal" }) => (
  <svg viewBox="0 0 12 12" aria-hidden="true">
    {of === "begin" && <rect className="begin" x={1} y={1} width={10} height={10} />}
    {of === "end" && <circle className="end" cx={6} cy={6} r={4.5} />}
    {of === "goal" && <path className="goal" d={STAR} transform="translate(6 6) scale(0.58)" />}
  </svg>
);
