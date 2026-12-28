// One measure for each day, as columns. All charts have the same color, because each one shows only one thing.

import { useState, type KeyboardEvent, type PointerEvent } from "react";
import { amount } from "../site/words";
import { topOf } from "./admin";

const day = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", timeZone: "UTC" });
export const nameOfDay = (it: string) => day.format(new Date(`${it}T00:00:00Z`));
export const sumOf = (values: readonly number[]) => values.reduce((sum, it) => sum + it, 0);

/** On a small axis: 20K */
const short = new Intl.NumberFormat("en-US", { notation: "compact" });
const onAxis = (value: number, top: number) => (top >= 10_000 ? short.format(value) : amount(value));

export function Columns({ title, one, days, values }: { title: string; one: string; days: readonly string[]; values: readonly number[] }) {
  const [at, setAt] = useState<number | null>(null);
  const top = topOf(Math.max(...values));
  const last = days.length - 1;
  const point = (event: PointerEvent<HTMLElement>) => {
    const { left, width } = event.currentTarget.getBoundingClientRect();
    setAt(Math.min(last, Math.max(0, Math.floor(((event.clientX - left) / width) * days.length))));
  };
  const step = (event: KeyboardEvent) => {
    const by = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (by === undefined) return;
    event.preventDefault();
    setAt(Math.min(last, Math.max(0, (at ?? last + 1) + by)));
  };
  return (
    <figure className="pane columns-chart">
      <figcaption>
        <h3>{title}</h3>
        <b>{amount(sumOf(values))}</b>
      </figcaption>
      <div className="plot">
        <ol className="scale" aria-hidden="true">
          {[top, top / 2, 0].map((it) => (
            <li key={it}>{onAxis(it, top)}</li>
          ))}
        </ol>
        <div className="columns" role="img" tabIndex={0} aria-label={`${title}: ${amount(sumOf(values))} in ${days.length} days, at most ${amount(Math.max(...values))} on one`} onPointerMove={point} onPointerDown={point} onPointerLeave={() => setAt(null)} onKeyDown={step} onBlur={() => setAt(null)}>
          {values.map((value, index) => (
            <span key={days[index]} className={index === at ? "is-at" : undefined}>
              {value > 0 && <i style={{ "--part": `${(value / top) * 100}%` }} />}
            </span>
          ))}
          {at !== null && (
            <p className="tip" role="status" style={{ "--at": (at + 0.5) / days.length }}>
              <b>{amount(values[at]!)}</b> {values[at] === 1 ? one : `${one}s`}
              <small>{at === last ? "Today so far" : nameOfDay(days[at]!)}</small>
            </p>
          )}
        </div>
      </div>
      <p className="ends" aria-hidden="true">
        <span>{nameOfDay(days[0]!)}</span>
        <span>Today</span>
      </p>
    </figure>
  );
}
