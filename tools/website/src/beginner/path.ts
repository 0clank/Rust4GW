// Which steps somebody has, and where they are on the way.

import { STAGES, STARTS, type Stage, type Start, type Step } from "./steps";

const isStart = (it: string | null): it is Start => STARTS.some(({ key }) => key === it);

export const stepsIn = ({ steps }: Stage, start: Start): Step[] => steps.filter(({ only }) => !only || only.includes(start));

/** All of them, one stage after the other. */
export const stepsOf = (start: Start): Step[] => STAGES.flatMap((it) => stepsIn(it, start));

/** What the address says, or else where the last ticked step that is not for everybody belongs to. */
export function startOf(asked: string | null, done: ReadonlySet<string>): Start {
  if (isStart(asked)) return asked;
  const own = STAGES.flatMap((it) => it.steps).filter((it) => it.only?.length === 1);
  const last = [...done].reverse().map((slug) => own.find((it) => it.slug === slug)).find((it) => it !== undefined);
  return last?.only?.[0] ?? STARTS[0].key;
}

/** The first step that is left. Whoever does not own what a step needs would never get past it, so those do not count. */
export const nextOf = (start: Start, done: ReadonlySet<string>): Step | null =>
  stepsOf(start).find((it) => !it.needs && !done.has(it.slug)) ?? null;
