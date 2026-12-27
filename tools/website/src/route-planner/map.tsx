// The map of the planner: the way, its steps, the foes, and a run that is watched.

import type { TargetedPointerEvent } from "preact";
import { memo } from "preact/compat";
import { useMemo } from "preact/hooks";
import { useNow, type Clock } from "../build-editor/clock";
import { placeOf, type Run } from "../build-editor/runs";
import { Board, Dots, type Area, type Place } from "../site/board";
import type { Outline } from "../site/data";
import { levelOf, pieces } from "./result";
import { drawn, placesOf, reachOf, type Part, type Point, type Step } from "./way";

/** Pixels around a pin in which a click means it. */
const NEAR = 20;

/** Steps at the same place share a pin. */
interface Pin {
  at: Point;
  steps: number[];
}

export function pinsOf(steps: readonly Step[], start: Point): Pin[] {
  const pins: Pin[] = [];
  placesOf(steps, start).forEach((at, step) => {
    const last = pins.at(-1);
    if (last && last.at[0] === at[0] && last.at[1] === at[1]) last.steps.push(step);
    else pins.push({ at, steps: [step] });
  });
  return pins;
}

/** "2–4" */
const nameOf = ({ steps }: Pin) => (steps.length > 1 ? `${steps[0]! + 1}–${steps.at(-1)! + 1}` : String(steps[0]! + 1));

/** All points of a step that can be moved, with how to put them somewhere else. */
function handlesOf(step: Step): { at: Point; moved: (to: Point) => Step }[] {
  const withPart = (index: number, part: Part): Step => ({ ...step, parts: step.parts.map((it, at) => (at === index ? part : it)) });
  return step.parts.flatMap((part, index) => {
    if (part.do === "walk") return part.points.map((at, point) => ({ at, moved: (to: Point) => withPart(index, { ...part, points: part.points.map((it, own) => (own === point ? to : it)) }) }));
    if (part.do === "skill") return part.foe ? [{ at: part.foe, moved: (to: Point) => withPart(index, { ...part, foe: to }) }] : [];
    return "at" in part ? [{ at: part.at, moved: (to: Point) => withPart(index, { ...part, at: to }) }] : [];
  });
}

const circlesOf = (step: Step) =>
  step.parts.flatMap((part) => ((part.do === "pull" || part.do === "among" || part.do === "fight") && part.range !== undefined ? [{ at: part.at, range: reachOf(part.range) }] : []));

const Land = memo(function Land({ outline, foes }: { outline: Outline; foes: readonly Point[] }) {
  return (
    <>
      <path class="ground" d={outline.path} />
      <Dots at={foes} />
    </>
  );
});

export interface PlanProps {
  label: string;
  outline: Outline;
  area: Area;
  /** Where foes stand at the beginning. */
  foes: readonly Point[];
  steps: readonly Step[];
  start: Point;
  chosen: number | null;
  choose: (step: number) => void;
  /** Nothing: a click on the map chooses a step. */
  put: ((x: number, y: number) => void) | null;
  /** `isFirst` is true when a finger begins to move a point. */
  move: (step: number, next: Step, isFirst: boolean) => void;
  /** The run that shows how much health is left where, if the way is still the same. */
  shown: Run | undefined;
  watched: { run: Run; clock: Clock } | null;
}

export function Plan(props: PlanProps) {
  const { outline, foes, steps, start, chosen, shown, watched } = props;
  const pins = useMemo(() => pinsOf(steps, start), [steps, start]);
  const line = useMemo(() => drawn(steps, start), [steps, start]);
  const colored = useMemo(() => shown && pieces(shown), [shown]);
  const step = chosen === null ? undefined : steps[chosen];
  const press = (x: number, y: number, unit: number) => {
    if (props.put) return props.put(x, y);
    const near = pins
      .map((pin) => ({ pin, away: Math.hypot(pin.at[0] - x, pin.at[1] - y) / unit }))
      .filter((it) => it.away < NEAR)
      .sort((a, b) => a.away - b.away)[0];
    if (!near) return;
    // Another click on a pin with several steps goes on to the next one
    const own = near.pin.steps;
    props.choose(own[(own.indexOf(chosen ?? -1) + 1) % own.length]!);
  };
  const path = (place: Place, points: readonly Point[]) => points.map(([x, y]) => place.at(x, y).map((it) => it.toFixed(1)).join(",")).join(" ");
  const marks = (place: Place) => (
    <>
      {!watched && step && circlesOf(step).map(({ at, range }, index) => {
        const [x, y] = place.at(...at);
        return <circle key={index} class="reach" cx={x} cy={y} r={range * place.scale} />;
      })}
      {!watched && !colored && <polyline class="planned" points={path(place, line)} />}
      {!watched && colored?.map(({ level, points }, index) => <polyline key={index} class={`gone is-${level}`} points={path(place, points)} />)}
      {watched && <Watched place={place} {...watched} />}
      {(() => {
        const [x, y] = place.at(...start);
        return <rect class="start" x={x - 6} y={y - 6} width={12} height={12} rx={2} />;
      })()}
      {!watched && step && chosen !== null && handlesOf(step).map((it, index) => <Handle key={index} place={place} {...it} move={(next, isFirst) => props.move(chosen, next, isFirst)} />)}
      {pins.map((pin) => {
        const [x, y] = place.at(...pin.at);
        const text = nameOf(pin);
        const half = 8 + text.length * 3.4;
        // Above the handle that can be moved
        const isOwn = chosen !== null && pin.steps.includes(chosen);
        return (
          <g key={pin.steps[0]} class={isOwn ? "pin is-chosen" : "pin"} transform={`translate(${x} ${isOwn ? y - 21 : y})`}>
            <rect x={-half} y={-12} width={2 * half} height={24} rx={12} />
            <text text-anchor="middle" y={4.5}>
              {text}
            </text>
          </g>
        );
      })}
    </>
  );
  return <Board label={props.label} area={props.area} all={outline} ground={<Land outline={outline} foes={watched ? NOBODY : foes} />} marks={marks} press={press} />;
}

const NOBODY: Point[] = [];

/** A point that can be moved. */
function Handle({ place, at, moved, move }: { place: Place; at: Point; moved: (to: Point) => Step; move: (next: Step, isFirst: boolean) => void }) {
  const [x, y] = place.at(...at);
  const hold = (event: TargetedPointerEvent<SVGGElement>) => {
    if (event.button !== 0) return;
    // The map stays where it is
    event.stopPropagation();
    const own = event.currentTarget;
    own.setPointerCapture(event.pointerId);
    move(moved(at), true);
  };
  const drag = (event: TargetedPointerEvent<SVGGElement>) => {
    if (!event.currentTarget.hasPointerCapture(event.pointerId)) return;
    event.stopPropagation();
    const { left, top } = event.currentTarget.ownerSVGElement!.getBoundingClientRect();
    const [toX, toY] = place.from(event.clientX - left, event.clientY - top);
    move(moved([Math.round(toX), Math.round(toY)]), false);
  };
  return (
    <g class="handle" onPointerDown={hold} onPointerMove={drag}>
      <circle class="around" cx={x} cy={y} r={18} />
      <circle cx={x} cy={y} r={6} />
    </g>
  );
}

/** The player and the foes of a run at the time of the clock. */
function Watched({ place, run, clock }: { place: Place; run: Run; clock: Clock }) {
  const now = useNow(clock);
  const look = Math.min(run.looks.at.length - 1, Math.floor(now / run.looks.every));
  const next = Math.min(run.looks.at.length - 1, look + 1);
  const from: Point = run.looks.at[look] ?? [0, 0];
  const to: Point = run.looks.at[next] ?? from;
  const part = Math.min(1, now / run.looks.every - look);
  const at = place.at(from[0] + (to[0] - from[0]) * part, from[1] + (to[1] - from[1]) * part);
  const gone = run.looks.at.slice(0, look + 1).map(([x, y]) => place.at(x, y).join(","));
  const health = run.looks.health[look]?.[0] ?? 0;
  return (
    <>
      <polyline class="planned" points={[...gone, at.join(",")].join(" ")} />
      {run.foes.map((foe, index) => {
        const [x, y] = place.at(...placeOf(foe, now));
        const isDead = foe.died !== null && foe.died <= now;
        return <circle key={index} class={isDead ? "foe is-dead" : foe.aside ? "foe is-aside" : "foe"} cx={x} cy={y} r={isDead ? 3 : 4.5} />;
      })}
      <circle class={`you is-${health > 0 ? levelOf(health) : "dead"}`} cx={at[0]} cy={at[1]} r={8} />
    </>
  );
}
