// The player: the stage, the party, and below them the time with everything that happens in the film.

import { useEffect, useLayoutEffect, useMemo, useReducer, useRef, useState, type CSSProperties, type KeyboardEvent as Press, type PointerEvent, type ReactNode } from "react";
import { clock, endOf, isSuccess } from "../build-editor/runs";
import type { Game } from "../build-editor/numbers";
import type { Glyph } from "../site/glyphs";
import { capital, whyOf } from "../site/words";
import { ClassTile, Sign } from "../site/ui";
import type { Film } from "./film";
import type { Land } from "./land";
import { SPEEDS, usePlayback, type Playback } from "./playback";
import { Show, type Mode } from "./show";
import { curveOf, type Moment } from "./story";

/** Milliseconds between two looks at the numbers beside the stage. */
const EACH = 120;
/** Milliseconds that a line below the stage can be read, at the usual speed. */
const READS = 3_600;
/** The film begins with its title. */
const TITLE = 3_200;
const [JUMP, PARTS] = [5_000, 240];

export const MARKS: Record<Moment["is"], { sign: Glyph; how: string }> = {
  boss: { sign: "eye", how: "bad" },
  "boss-died": { sign: "skull", how: "good" },
  "member-died": { sign: "skull", how: "bad" },
  "ally-died": { sign: "skull", how: "bad" },
  revived: { sign: "spark", how: "good" },
  door: { sign: "pull", how: "fair" },
  goal: { sign: "flag", how: "good" },
  shrine: { sign: "swap", how: "bad" },
  won: { sign: "star", how: "good" },
  lost: { sign: "close", how: "bad" },
};
/** These are on the line of the time. The others would hide them. */
const isMarked = ({ is }: Moment) => is !== "revived" && is !== "boss";

interface PlayerProps {
  game: Game;
  film: Film;
  lands: ReadonlyMap<number, Land>;
  /** What the viewer has to know before it begins. */
  note?: string | undefined;
  close: () => void;
  /** What else one can do when the film is over. */
  more?: ReactNode;
}

export function Player({ game, film, lands, note, close, more }: PlayerProps) {
  const [stage, names, box] = [useRef<HTMLCanvasElement>(null), useRef<HTMLCanvasElement>(null), useRef<HTMLElement>(null)];
  const [show, setShow] = useState<Show | null>(null);
  const [failed, setFailed] = useState("");
  const [isNoted, setNoted] = useState(false);
  const [, change] = useReducer((it: number) => it + 1, 0);
  const told = useRef(() => {});
  useEffect(() => {
    let made: Show;
    try {
      made = new Show(game, film, lands, stage.current!, names.current!, () => told.current(), change);
    } catch (error) {
      return setFailed(whyOf(error));
    }
    setShow(made);
    // Who does not want things to move begins it with the button
    if (!matchMedia("(prefers-reduced-motion: reduce)").matches) made.playback.change({ plays: true });
    return () => made.close();
  }, [game, film, lands]);

  // Only so often, because the stage has more to do
  const last = useRef(0);
  told.current = () => {
    const now = performance.now();
    if (now - last.current < EACH && show?.playback.plays) return;
    last.current = now;
    change();
  };

  return (
    <main className="cinema" ref={box}>
      <div className={show?.isAway ? "stage is-away" : "stage"}>
        <canvas ref={stage} aria-label={`The film of ${film.name}`} />
        <canvas ref={names} className="names" aria-hidden="true" />
        <div className="shade" aria-hidden="true" />
        {failed && <p className="failed wrong">{failed}</p>}
        {show && (
          <>
            <Heading film={film} show={show} close={close} />
            <Bosses show={show} />
            <Party show={show} />
            <Words show={show} film={film} more={more} />
            {note && !isNoted && (
              <p className="note" role="status">
                {note}
                <button type="button" className="ghost icon-only" aria-label="Close" onClick={() => setNoted(true)}>
                  <Sign of="close" size={12} />
                </button>
              </p>
            )}
          </>
        )}
      </div>
      {show && <Controls show={show} film={film} box={box} />}
    </main>
  );
}

function Heading({ film, show, close }: { film: Film; show: Show; close: () => void }) {
  const { mode, followed } = show;
  const name = followed === null ? null : (show.cast.of.get(followed)?.name ?? "Somebody");
  const lead = (it: Mode) => () => show.lead(it);
  return (
    <header>
      <div>
        <button type="button" className="ghost icon-only" onClick={close} aria-label="To the cinema" title="To the cinema">
          <Sign of="left" />
        </button>
        <h1>{film.name}</h1>
        <span className="quiet">
          {capital(film.team.mode)} mode, {film.team.name}
        </span>
      </div>
      <div role="group" aria-label="Camera">
        <button type="button" className="ghost" aria-pressed={mode === "director"} onClick={lead("director")} title="The camera follows the fight by itself (C)">
          Director
        </button>
        {name !== null && (
          <button type="button" className="ghost" aria-pressed="true" title="The camera stays with one" onClick={lead("director")}>
            {name}
            <Sign of="close" size={12} />
          </button>
        )}
        <button type="button" className="ghost" aria-pressed={mode === "free"} onClick={lead("free")} title="Drag the land, and turn with the right button (V)">
          Free
        </button>
      </div>
    </header>
  );
}

export function Bosses({ show }: { show: Show }) {
  const bosses = show.bosses();
  if (bosses.length === 0) return null;
  return (
    <ul className="bosses">
      {bosses.map(({ actor, health }) => (
        <li key={actor.id} className={`of-${actor.shape}`}>
          <button type="button" className="bare" onClick={() => show.lead("follow", actor.id)}>
            {actor.name ?? "Boss"}
          </button>
          <span className="health" style={{ "--part": `${health}%` } as CSSProperties} />
        </li>
      ))}
    </ul>
  );
}

function Party({ show }: { show: Show }) {
  const { now } = show.playback;
  return (
    <ul className="party" aria-label="The party">
      {show.cast.party.map((actor) => {
        const health = Math.round(actor.healthAt(now));
        const isFollowed = show.followed === actor.id;
        return (
          <li key={actor.id} className={`of-${actor.shape}${health <= 0 ? " is-dead" : ""}${health > 0 && health < 35 ? " is-low" : ""}`}>
            <button type="button" aria-pressed={isFollowed} onClick={() => (isFollowed ? show.lead("director") : show.lead("follow", actor.id))} title={isFollowed ? "Back to the director" : `Stay with ${actor.name ?? "this one"}`}>
              <ClassTile of={actor.shape} />
              <span className="name">{actor.name}</span>
              <span className="skill">{health <= 0 ? "Dead" : show.skillAt(actor)}</span>
              <span className="health" style={{ "--part": `${health}%` } as CSSProperties}>
                <span className="unseen">{health}% health</span>
              </span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}

/** The title, what just happened, and the end. */
function Words({ show, film, more }: { show: Show; film: Film; more: ReactNode }) {
  const { playback, moments } = show;
  const { now, end, speed } = playback;
  if (now >= end) {
    const { run, team } = film;
    return (
      <div className="card is-end">
        <p className={isSuccess(run) ? "good" : "bad"}>{endOf(run)}</p>
        <h2>{film.name}</h2>
        <p>
          {team.name}, {clock(end)}
        </p>
        <button type="button" className="act" onClick={() => playback.toggle()}>
          Watch again
        </button>
        {more}
      </div>
    );
  }
  if (now < TITLE && moments.every((it) => it.t > now)) {
    return (
      <div className="card" style={{ opacity: Math.min(1, (TITLE - now) / 900) }}>
        <h2>{film.name}</h2>
        <p>
          {film.team.name}, {film.team.mode} mode
        </p>
      </div>
    );
  }
  return <Told show={show} speed={speed} />;
}

/** A title for a boss, and a line for everything else. */
export function Told({ show, speed }: { show: Show; speed: number }) {
  const { playback, moments } = show;
  const { now } = playback;
  const reads = READS * Math.max(1, speed);
  const recent = moments.filter((it) => it.t <= now && it.t > now - reads);
  const boss = recent.findLast((it) => it.is === "boss" && it.t > now - Math.max(2_700, reads * 0.75));
  const line = recent.findLast((it) => it.is !== "boss");
  const actor = boss?.who === undefined ? undefined : show.cast.of.get(boss.who);
  return (
    <>
      {boss && actor && (
        <div className={`intro of-${actor.shape}`} key={boss.t}>
          <h2>{boss.text}</h2>
          <p>
            Boss, level {actor.who.level}
            {actor.shape !== "nobody" && `, ${actor.shape}`}
          </p>
        </div>
      )}
      {line && (
        <p className={`line ${MARKS[line.is].how}`} key={line.t + line.text} role="status">
          <Sign of={MARKS[line.is].sign} size={15} />
          {line.text}
        </p>
      )}
    </>
  );
}

function Controls({ show, film, box }: { show: Show; film: Film; box: { readonly current: HTMLElement | null } }) {
  const { playback, names } = show;
  usePlayback(playback);
  const [isWhole, setWhole] = useState(false);
  const [said, setSaid] = useState("");
  useEffect(() => {
    const hear = () => setWhole(document.fullscreenElement !== null);
    document.addEventListener("fullscreenchange", hear);
    return () => document.removeEventListener("fullscreenchange", hear);
  }, []);
  const toggleWhole = () => void (document.fullscreenElement ? document.exitFullscreen() : box.current?.requestFullscreen())?.catch(() => {});
  const copy = () => {
    navigator.clipboard.writeText(location.href).then(() => setSaid("Copied"), () => setSaid("Not allowed"));
    setTimeout(() => setSaid(""), 2_000);
  };
  const faster = (by: number) => {
    const at = SPEEDS.indexOf(playback.speed as (typeof SPEEDS)[number]);
    playback.change({ speed: SPEEDS[Math.min(SPEEDS.length - 1, Math.max(0, at + by))]! });
  };
  const press = useRef((_: KeyboardEvent) => {});
  press.current = (event) => {
    const { target, key } = event;
    if (event.ctrlKey || event.metaKey || event.altKey || target instanceof HTMLInputElement || target instanceof HTMLSelectElement || document.querySelector("dialog[open]")) return;
    const member = show.cast.party[Number(key) - 1];
    if (key === " ") {
      // It presses what has the focus
      if (target instanceof HTMLElement && target.matches("button, a")) return;
      playback.toggle();
    } else if (key === "ArrowRight" || key === "ArrowLeft") {
      if (target instanceof HTMLElement && target.matches('[role="slider"]')) return;
      playback.go(playback.now + (key === "ArrowRight" ? JUMP : -JUMP));
    } else if (key === "ArrowUp" || key === "ArrowDown") faster(key === "ArrowUp" ? 1 : -1);
    else if (key === "f") toggleWhole();
    else if (key === "c") show.lead("director");
    else if (key === "v") show.lead("free");
    else if (key === "n") show.show({ names: !names.names });
    else if (member) show.lead("follow", member.id);
    else return;
    event.preventDefault();
  };
  useEffect(() => {
    const hear = (event: KeyboardEvent) => press.current(event);
    addEventListener("keydown", hear);
    return () => removeEventListener("keydown", hear);
  }, []);
  const next = show.scenes.find((it) => it.from > playback.now + 500);
  return (
    <section className="controls" aria-label="Film">
      <Line show={show} film={film} />
      <div className="row">
        <button type="button" className="act icon-only" onClick={() => playback.toggle()} aria-label={playback.plays ? "Pause" : "Play"} title={playback.plays ? "Pause (Space)" : "Play (Space)"}>
          <Sign of={playback.plays ? "pause" : "play"} />
        </button>
        <Time playback={playback} />
        <button type="button" className="ghost" disabled={!next} onClick={() => next && playback.go(next.from)}>
          Next fight
        </button>
        <label>
          <span className="quiet">Speed</span>
          <select value={playback.speed} onChange={(event) => playback.change({ speed: Number(event.target.value) })}>
            {SPEEDS.map((it) => (
              <option key={it} value={it}>
                {it}×
              </option>
            ))}
          </select>
        </label>
        <button type="button" className="ghost" aria-pressed={playback.isHurrying} onClick={() => playback.change({ isHurrying: !playback.isHurrying })} title="Faster on the way from one fight to the next">
          Hurry between fights
        </button>
        <span className="last" />
        <button type="button" className="ghost" aria-pressed={names.names} onClick={() => show.show({ names: !names.names })} title="Names and health (N)">
          Names
        </button>
        <button type="button" className="ghost" aria-pressed={names.numbers} onClick={() => show.show({ numbers: !names.numbers })} title="Damage and healing over everybody">
          Numbers
        </button>
        <button type="button" className="ghost" onClick={copy} title="Whoever opens it plays the same run on their own computer">
          <Sign of="link" /> <span aria-live="polite">{said || "Copy link"}</span>
        </button>
        <button type="button" className="ghost icon-only" onClick={toggleWhole} aria-pressed={isWhole} aria-label="Whole screen" title="Whole screen (F)">
          <Sign of="fit" />
        </button>
      </div>
    </section>
  );
}

const Time = ({ playback }: { playback: Playback }) => (
  <span className="time number">
    {clock(playback.now)} <span className="quiet">of {clock(playback.end)}</span>
  </span>
);

/** The time: above the line what the party does to its foes, below it what it takes, and what happens when. */
function Line({ show, film }: { show: Show; film: Film }) {
  const { playback, scenes, moments } = show;
  const { end, now } = playback;
  const [over, setOver] = useState<number | null>(null);
  const line = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(900);
  useLayoutEffect(() => {
    const watch = new ResizeObserver(([it]) => setWidth(it!.contentRect.width));
    watch.observe(line.current!);
    return () => watch.disconnect();
  }, []);
  const paths = useMemo(() => {
    const { dealt, taken } = curveOf(film, end, PARTS);
    // The root shows small fights beside large ones
    const most = Math.sqrt(Math.max(1, ...dealt, ...taken));
    const path = (all: number[], side: 1 | -1) => `M0 20${all.map((it, at) => `L${((at + 0.5) / PARTS) * 1000} ${20 - (side * 18 * Math.sqrt(it)) / most}`).join("")}L1000 20Z`;
    return { dealt: path(dealt, 1), taken: path(taken, -1) };
  }, [film, end]);
  const marks = useMemo(() => {
    // Those that would lie on each other become one
    const all: { t: number; moments: Moment[] }[] = [];
    for (const it of moments.filter(isMarked)) {
      const last = all.at(-1);
      if (last && ((it.t - last.t) / end) * width < 15) last.moments.push(it);
      else all.push({ t: it.t, moments: [it] });
    }
    return all;
  }, [moments, end, width]);
  const percent = (t: number) => `${(t / end) * 100}%`;
  const at = (event: PointerEvent) => {
    const { left, width: wide } = line.current!.getBoundingClientRect();
    return Math.min(end, Math.max(0, ((event.clientX - left) / wide) * end));
  };
  const keys = (event: Press) => {
    const step = { ArrowRight: JUMP, ArrowLeft: -JUMP, PageUp: 30_000, PageDown: -30_000, Home: -Infinity, End: Infinity }[event.key];
    if (step === undefined) return;
    event.preventDefault();
    playback.go(now + step);
  };
  const near = over === null ? undefined : marks.findLast((it) => Math.abs(it.t - over) / end < 0.008);
  return (
    <div
      className="timeline"
      ref={line}
      role="slider"
      tabIndex={0}
      aria-label="Time of the film"
      aria-valuemin={0}
      aria-valuemax={Math.round(end / 1_000)}
      aria-valuenow={Math.round(now / 1_000)}
      aria-valuetext={`${clock(now)} of ${clock(end)}`}
      onKeyDown={keys}
      onPointerDown={(event) => {
        event.currentTarget.setPointerCapture(event.pointerId);
        playback.go(at(event));
      }}
      onPointerMove={(event) => {
        setOver(at(event));
        if (event.buttons === 1) playback.go(at(event));
      }}
      onPointerLeave={() => setOver(null)}
    >
      {scenes.map((it) => (
        <span key={it.from} className="fight" style={{ left: percent(it.from), width: percent(Math.min(end, it.to) - it.from) }} />
      ))}
      <svg viewBox="0 0 1000 40" preserveAspectRatio="none" aria-hidden="true">
        <path className="dealt" d={paths.dealt} />
        <path className="taken" d={paths.taken} />
      </svg>
      <span className="gone" style={{ width: percent(now) }} />
      {marks.map(({ t, moments: [first, ...more] }) => (
        <span key={t} className={`mark ${MARKS[first!.is].how}`} style={{ left: percent(t) }}>
          <Sign of={MARKS[first!.is].sign} size={13} />
          {more.length > 0 && <small>{more.length + 1}</small>}
        </span>
      ))}
      <span className="needle" style={{ left: percent(now) }} />
      {over !== null && (
        <span className="tip" style={{ left: `clamp(110px, ${percent(over)}, 100% - 110px)` }}>
          <b className="number">{clock(near?.t ?? over)}</b>
          {near?.moments.slice(0, 4).map((it, i) => <span key={i}>{it.text}</span>)}
          {near && near.moments.length > 4 && <span className="quiet">and {near.moments.length - 4} more</span>}
        </span>
      )}
    </div>
  );
}
