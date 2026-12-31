// What lies over a map while the camera flies: the way, its stops, the words about the place, and the buttons for the time.

import "./style.css";
import { useEffect, useMemo, type CSSProperties } from "react";
import type { Land } from "../cinema/land";
import type { Opened } from "../deep/use";
import type { Point } from "../route-planner/way";
import type { Place } from "../site/board";
import type { Glyph } from "../site/glyphs";
import { Sign } from "../site/ui";
import { clock } from "../site/words";
import { Flight, optionsFor, type Ground, type Stop, type StopKind } from "./flight";
import { Pilot, usePilot } from "./pilot";
import type { Named } from "./tour";

export const KINDS: Record<StopKind, { sign: Glyph; name: string }> = {
  start: { sign: "flag", name: "Start" },
  task: { sign: "check", name: "To do" },
  door: { sign: "pull", name: "Door" },
  boss: { sign: "skull", name: "Boss" },
  danger: { sign: "warning", name: "Take care" },
  ally: { sign: "user", name: "Ally" },
  end: { sign: "star", name: "End" },
};
const SPEEDS = [1, 2, 4];
/** Who is farther from the camera than this has no name while it flies, or the names would lie on each other. */
const FAR = 4_500;
const NOBODY: readonly Stop[] = [];

/** Along the way it stays on the same one of two bridges. */
const groundOf = (land: Land): Ground => (line) => {
  let before: number | undefined;
  return line.map(([x, y]) => (before = land.standAt(x, y, before)));
};

/** Somebody who leads the camera along the lines, as soon as the map is there in 3D. The lists have to stay the same as long as nothing in them changes. */
export function useFlight(view: Opened | null, kind: "tour" | "route", lines: readonly (readonly Point[])[], stops: readonly Stop[], beside = NOBODY): Pilot | null {
  const pilot = useMemo(
    () => (view && lines.some((it) => it.length > 0) ? new Pilot(new Flight(lines, stops, groundOf(view.land), optionsFor(kind, lines), beside), view) : null),
    [view, lines, stops, beside],
  );
  useEffect(() => () => pilot?.close(), [pilot]);
  return pilot;
}

/** The words about where the camera is, and below them the time. It belongs into the children of a map. */
export function FilmBar({ pilot, close }: { pilot: Pilot; close?: () => void }) {
  usePilot(pilot);
  const { flight, playback } = pilot;
  const { now, end, plays, speed } = playback;
  const told = flight.told(now);
  const stops = flight.halts.filter((it) => !it.isBrief);
  const faster = () => playback.change({ speed: SPEEDS[(SPEEDS.indexOf(speed) + 1) % SPEEDS.length]! });
  const [time, whole, isDone] = [clock(now / 1_000), clock(end / 1_000), now >= end];
  return (
    <div className="film">
      <div role="status">
        {told && (
          <div className={`film-words is-${told.is}`} key={told.from}>
            <Sign of={KINDS[told.is].sign} size={20} />
            <div>
              <h2>{told.title}</h2>
              {told.text && <p>{told.text}</p>}
            </div>
          </div>
        )}
      </div>
      <div className="film-bar" role="group" aria-label="Flight">
        <button type="button" className="act icon-only" onClick={() => pilot.toggle()} aria-label={plays ? "Pause" : isDone ? "Fly again" : "Fly"} title={plays ? "Pause" : isDone ? "Fly again" : "Fly"}>
          <Sign of={plays ? "pause" : "play"} />
        </button>
        {stops.length > 0 && (
          <button type="button" className="ghost icon-only" onClick={() => pilot.step(-1)} aria-label="The stop before" title="The stop before">
            <Sign of="left" />
          </button>
        )}
        <span className="film-time">
          {stops.map((it) => (
            <i key={it.from} className={`is-${it.is}`} style={{ "--at": it.from / end } as CSSProperties} />
          ))}
          <input type="range" min={0} max={Math.round(end)} step={100} value={Math.round(now)} aria-label="Time of the flight" aria-valuetext={`${time} of ${whole}`} onChange={(event) => pilot.go(Number(event.target.value))} />
        </span>
        {stops.length > 0 && (
          <button type="button" className="ghost icon-only" onClick={() => pilot.step(1)} aria-label="The next stop" title="The next stop">
            <Sign of="right" />
          </button>
        )}
        <span className="number film-clock">
          {time} <span className="quiet">of {whole}</span>
        </span>
        <button type="button" className="ghost number" onClick={faster} aria-label={`Speed: ${speed} times`} title="Faster, or back to the usual speed">
          {speed}×
        </button>
        {close && (
          <button type="button" className="ghost icon-only" onClick={close} aria-label="End the flight" title="End the flight">
            <Sign of="close" />
          </button>
        )}
      </div>
    </div>
  );
}

const moved = (place: Place, [x, y]: Point) => `translate(${place.at(x, y).map(Math.round).join(" ")})`;

/** The way, the stops with their numbers, and the names of bosses. `from` is where the camera is, if it flies. */
export function FilmMarks({ place, lines, stops, bosses, from }: { place: Place; lines: readonly (readonly Point[])[]; stops: readonly Stop[]; bosses: readonly Named[]; from: Point | null }) {
  const isNear = ([x, y]: Point) => from === null || Math.hypot(x - from[0], y - from[1]) < FAR;
  const numbered = stops.filter((it) => !it.isBrief).map((it, at) => ({ ...it, number: at + 1, at: it.look ?? it.at }));
  return (
    <>
      {lines.map((it, at) => (
        <path key={at} className="film-way" d={place.line(it)} />
      ))}
      {bosses.filter((it) => isNear(it.at)).map(({ name, at, onlyIf }, index) => (
        <g key={index} className="film-name" transform={moved(place, at)}>
          {!place.isDeep && <circle r={5} />}
          <text y={place.isDeep ? 18 : -11}>{onlyIf ? `${name}?` : name}</text>
        </g>
      ))}
      {numbered.filter((it) => isNear(it.at)).toReversed().map(({ number, at, is }) => (
        <g key={number} className={`film-stop is-${is}`} transform={moved(place, at)}>
          <circle r={11} />
          <text y={4.5}>{number}</text>
        </g>
      ))}
    </>
  );
}
