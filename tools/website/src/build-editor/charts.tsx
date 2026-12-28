// Charts of the page with all details: lines over the time of a run, and a bar that is divided.

import { useLayoutEffect, useRef, useState } from "react";
import { clock, tenths } from "./runs";

export interface Line {
  name: string;
  /** One for each step. */
  values: number[];
}

const LEAST_WIDTH = 460;
const LEFT = 46;
/** For the names at the ends, if there is more than one line. */
const NAMES = 96;
const TOP = 8;
/** So many values are read best on an axis. */
const TICKS = 4;

/** The next higher one of 1, 2, 5, 10, 20 and so on. */
function stepOf(most: number, count: number): number {
  const wanted = Math.max(1e-6, most / count);
  const ten = 10 ** Math.floor(Math.log10(wanted));
  return [1, 2, 5, 10].map((it) => it * ten).find((it) => it >= wanted)!;
}

const SECONDS = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600];

/** `from` and `every` are milliseconds. Two or more lines have a legend. */
export function Lines(props: { label: string; lines: Line[]; from: number; every: number; height?: number; most?: number }) {
  const { label, lines, from, every, height = 190 } = props;
  const [at, setAt] = useState<number | null>(null);
  // Drawn as wide as it is shown, so that its words are as large as all others
  const box = useRef<HTMLElement>(null);
  const [wide, setWidth] = useState(1_000);
  useLayoutEffect(() => {
    const watch = new ResizeObserver(() => setWidth(Math.max(LEAST_WIDTH, box.current?.clientWidth ?? 0)));
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, []);
  const right = lines.length > 1 ? NAMES : 14;
  const count = Math.max(1, ...lines.map((it) => it.values.length));
  const highest = Math.max(1, props.most ?? 0, ...lines.flatMap((it) => it.values));
  const step = stepOf(highest, TICKS);
  const most = Math.ceil(highest / step) * step;
  const bottom = height - 22;
  const x = (index: number) => LEFT + ((wide - LEFT - right) * index) / Math.max(1, count - 1);
  const y = (value: number) => bottom - ((bottom - TOP) * Math.max(0, value)) / most;
  const length = ((count - 1) * every) / 1_000;
  const apart = SECONDS.find((it) => (length / it) * 74 <= wide - LEFT - right) ?? 1_200;
  const times = Array.from({ length: Math.floor(length / apart) + 1 }, (_, index) => index * apart);
  const levels = Array.from({ length: Math.round(most / step) + 1 }, (_, index) => index * step);
  // The names at the ends must not lie on each other
  const ends = lines
    .map((it, index) => ({ index, name: it.name, y: y(it.values.at(-1) ?? 0) }))
    .sort((a, b) => a.y - b.y);
  ends.forEach((it, index) => {
    if (index > 0) it.y = Math.max(it.y, ends[index - 1]!.y + 15);
  });
  const over = Math.max(0, (ends.at(-1)?.y ?? 0) - bottom);
  return (
    <figure className="lines" ref={box}>
      <figcaption>{label}</figcaption>
      <svg
        viewBox={`0 0 ${wide} ${height}`}
        role="img"
        aria-label={label}
        onPointerMove={(event) => {
          const { left, width } = event.currentTarget.getBoundingClientRect();
          const wanted = (((event.clientX - left) / width) * wide - LEFT) / (wide - LEFT - right);
          setAt(Math.round(Math.min(1, Math.max(0, wanted)) * (count - 1)));
        }}
        onPointerLeave={() => setAt(null)}
      >
        {levels.map((it) => (
          <g key={it} className="level">
            <path d={`M${LEFT} ${y(it)}H${wide - right}`} />
            <text x={LEFT - 8} y={y(it) + 4}>
              {it.toLocaleString("en-US")}
            </text>
          </g>
        ))}
        {times.map((it) => (
          <text key={it} className="time" x={x((it * 1_000) / every)} y={height - 4}>
            {clock(from + it * 1_000)}
          </text>
        ))}
        {lines.map((it, index) => (
          <polyline key={it.name} className={`color-${index}`} points={it.values.map((value, own) => `${x(own).toFixed(1)},${y(value).toFixed(1)}`).join(" ")} />
        ))}
        {lines.length > 1 &&
          ends.map((it) => (
            <text key={it.name} className="end" x={wide - right + 8} y={it.y - over + 4}>
              {it.name}
            </text>
          ))}
        {at !== null && (
          <g className="cross">
            <path d={`M${x(at)} ${TOP}V${bottom}`} />
            {lines.map((it, index) => (
              <circle key={it.name} className={`color-${index}`} cx={x(at)} cy={y(it.values[at] ?? 0)} r={4.5} />
            ))}
          </g>
        )}
      </svg>
      {at !== null && (
        <div className="read" style={{ left: `${(100 * x(at)) / wide}%` }} data-side={at > count / 2 ? "left" : "right"}>
          <b>{clock(from + at * every)}</b>
          {lines.map((it, index) => (
            <span key={it.name}>
              <i className={`color-${index}`} />
              {it.name} <b>{tenths(it.values[at] ?? 0)}</b>
            </span>
          ))}
        </div>
      )}
      {lines.length > 1 && (
        <ul className="legend">
          {lines.map((it, index) => (
            <li key={it.name}>
              <i className={`color-${index}`} /> {it.name}
            </li>
          ))}
        </ul>
      )}
    </figure>
  );
}

/** What a time is made of, in percent. What is left of the bar is what is left of the time. */
export function Shares({ parts }: { parts: { name: string; percent: number }[] }) {
  return (
    <span className="shares">
      {parts.map((it, index) => it.percent >= 0.5 && <span key={it.name} className={`color-${index}`} style={{ width: `${it.percent}%` }} />)}
    </span>
  );
}
