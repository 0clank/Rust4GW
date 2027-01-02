// The level of the character over the time of the story, with the chapters behind it.

import { useLayoutEffect, useRef, useState } from "react";
import { clock } from "../site/words";
import { chaptersOf, levelsOf, type Played, type Side, type Story } from "./story";

const HEIGHT = 190;
const LEFT = 30;
const RIGHT = 12;
/** For the names of the chapters. */
const TOP = 24;
const BOTTOM = HEIGHT - 22;
const MOST = 20;
const LEVELS = [1, 5, 10, 15, 20];
const HOUR = 3_600;
/** So many pixels keep two times apart, and a letter is about so wide. */
const APART = 54;
const LETTER = 6.6;

/** When each step was over, in seconds since the beginning. */
function endsOf(played: readonly Played[]): { end: number; step: Played }[] {
  let end = 0;
  return played.map((step) => ({ step, end: (end += step.seconds) }));
}

export function LevelChart({ story: { steps, played }, side }: { story: Story; side: Side }) {
  const box = useRef<HTMLElement>(null);
  const [wide, setWide] = useState(800);
  const [at, setAt] = useState<number | null>(null);
  useLayoutEffect(() => {
    const watch = new ResizeObserver(() => setWide(Math.max(260, box.current?.clientWidth ?? 0)));
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, []);
  const ends = endsOf(played);
  const length = ends.at(-1)?.end ?? 0;
  if (length === 0) return <figure className="told-levels" ref={box} />;
  const x = (seconds: number) => LEFT + ((wide - LEFT - RIGHT) * seconds) / length;
  const y = (level: number) => BOTTOM - ((BOTTOM - TOP) * (level - 1)) / (MOST - 1);
  const levels = levelsOf(played);
  const levelAt = (seconds: number) => levels.findLast(([from]) => from <= seconds)?.[1] ?? 1;
  const line = levels.map(([from, level], index) => `${index === 0 ? "M" : "H"}${x(from).toFixed(1)}${index === 0 ? " " : "V"}${y(level).toFixed(1)}`);
  const hours = [1, 2, 3, 6].find((it) => x(it * HOUR) - LEFT >= APART) ?? 12;
  const times = Array.from({ length: Math.floor(length / (hours * HOUR)) + 1 }, (_, index) => index * hours);
  const chapters = chaptersOf(steps, side).flatMap(({ name, steps: own }) => {
    const own_ends = ends.filter(({ step }) => own.some(([index]) => index === step.index));
    return own_ends.length === 0 ? [] : [{ name, from: own_ends[0]!.end - own_ends[0]!.step.seconds, to: own_ends.at(-1)!.end }];
  });
  const read = at === null ? null : { level: levelAt(at), step: ends.find(({ end }) => end >= at)?.step };
  return (
    <figure className="told-levels" ref={box}>
      <figcaption>Level over the time in the game, in hours</figcaption>
      <svg
        viewBox={`0 0 ${wide} ${HEIGHT}`}
        role="img"
        aria-label={`The level of the character: 20 is reached after ${clock(levels.find(([, level]) => level === MOST)?.[0] ?? length)}`}
        onPointerMove={(event) => {
          const { left, width } = event.currentTarget.getBoundingClientRect();
          const part = (((event.clientX - left) / width) * wide - LEFT) / (wide - LEFT - RIGHT);
          setAt(Math.min(1, Math.max(0, part)) * length);
        }}
        onPointerLeave={() => setAt(null)}
      >
        {LEVELS.map((it) => (
          <g key={it} className="level">
            <path d={`M${LEFT} ${y(it)}H${wide - RIGHT}`} />
            <text x={LEFT - 8} y={y(it) + 4}>
              {it}
            </text>
          </g>
        ))}
        {chapters.map(({ name, from, to }) => (
          <g key={name} className="chapter">
            {from > 0 && <path d={`M${x(from)} ${TOP - 16}V${BOTTOM}`} />}
            {x(to) - x(from) > name.length * LETTER + 8 && (
              <text x={x(from) + 6} y={TOP - 8}>
                {name}
              </text>
            )}
          </g>
        ))}
        {times.map((it) => (
          <text key={it} className="time" x={x(it * HOUR)} y={HEIGHT - 5}>
            {it}
          </text>
        ))}
        <path className="line" d={`${line.join("")}H${x(length).toFixed(1)}`} />
        {at !== null && (
          <g className="cross">
            <path d={`M${x(at)} ${TOP}V${BOTTOM}`} />
            <circle cx={x(at)} cy={y(levelAt(at))} r={4.5} />
          </g>
        )}
      </svg>
      {at !== null && read && (
        <div className="read" style={{ left: `${(100 * x(at)) / wide}%` }} data-side={at > length / 2 ? "left" : "right"}>
          <b>Level {read.level}</b> after {clock(at)}
          <span>{read.step?.name}</span>
        </div>
      )}
    </figure>
  );
}
