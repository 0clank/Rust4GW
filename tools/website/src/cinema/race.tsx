// Two films beside each other: one game of the finals of the weekly tournament. Both follow the same time, so one sees who is faster.

import { useEffect, useMemo, useReducer, useRef, useState, type CSSProperties, type PointerEvent } from "react";
import { Game } from "../build-editor/numbers";
import { clock, isSuccess, type Line } from "../build-editor/runs";
import { readTeam } from "../build-editor/team";
import { outcomeOf } from "../leaderboard/leaderboard";
import { costOfOutcome } from "../measured/results";
import { Bar } from "../site/bar";
import { loadFacts } from "../site/load";
import { LoadingPart } from "../site/loading";
import { linkTo, remember } from "../site/now";
import { ClassTile, Sign } from "../site/ui";
import { clock as clockOf, count, whyOf } from "../site/words";
import { askRace } from "../tournament/calls";
import { seeFinal } from "../tournament/seen";
import { linkToRace, winnerOfGame, WINS, type Race, type Runner, type WhichRace } from "../tournament/tournament";
import { NAME_OF } from "../tournament/week";
import type { Film } from "./film";
import type { Land } from "./land";
import { keepFilm, keptFilm, playFilmIn } from "./play";
import { Playback, SPEEDS, usePlayback } from "./playback";
import { Bosses, MARKS, Told } from "./player";
import { Show } from "./show";
import { standingAt } from "./standing";
import { endOfFilm } from "./story";

/** Milliseconds between two looks at the numbers beside the stages. */
const EACH = 120;
const JUMP = 5_000;

interface Side {
  film: Film;
  /** Who has entered the team. */
  by: string;
}
interface Ready {
  game: Game;
  race: Race;
  sides: [Side, Side];
  lands: ReadonlyMap<number, Land>;
}

type Hears = [hear: (line: Line) => void, hear: (line: Line) => void];

/** Both runs are played at the same time, unless this browser has played them before. */
async function openRace(which: WhichRace, hears: Hears, landsOf: (film: Film) => Promise<ReadonlyMap<number, Land>>, signal: AbortSignal): Promise<Ready> {
  const [facts, told] = await Promise.all([loadFacts(), askRace({ data: which })]);
  const race = JSON.parse(told) as Race | null;
  if (!race) throw new Error("This game is not there, or it is not shown yet.");
  const game = new Game(facts);
  const filmOf = async ({ team: value, party }: Runner, at: 0 | 1) => {
    const key = `${linkToRace(which)}/${at}`;
    const before = await keptFilm(key);
    if (before) return before;
    const team = readTeam(game.basics, value);
    if (!team) throw new Error("One of the teams cannot be read.");
    const film = await playFilmIn(game, race.setting, team, party, race.seed, hears[at], signal);
    void keepFilm(key, film);
    return film;
  };
  const [one, other] = await Promise.all([filmOf(race.one, 0), filmOf(race.other, 1)]);
  // Both are on the same maps, unless one of them was lost before the next one
  const first = await landsOf(one);
  const lands = other.run.maps.every(([, map]) => first.has(map)) ? first : await landsOf(other);
  return { game, race, sides: [{ film: one, by: race.one.by }, { film: other, by: race.other.by }], lands };
}

export function RacePage({ which, landsOf }: { which: WhichRace; landsOf: (film: Film) => Promise<ReadonlyMap<number, Land>> }) {
  const [ready, setReady] = useState<Ready | null>(null);
  const [failed, setFailed] = useState("");
  const [lines, setLines] = useState<[Line | null, Line | null]>([null, null]);
  useEffect(() => {
    const stop = new AbortController();
    const { signal } = stop;
    const hear = (at: 0 | 1) => (line: Line) => void (signal.aborted || setLines((all) => (at === 0 ? [line, all[1]] : [all[0], line])));
    openRace(which, [hear(0), hear(1)], landsOf, signal).then(
      (it) => {
        if (signal.aborted) return;
        const title = it.sides.map(({ film }) => film.team.name).join(" against ");
        document.title = `${title} - Fight cinema - Rust4GW`;
        remember({ tool: "cinema", title, note: `weekly tournament, game ${which.game + 1}`, link: location.pathname + location.hash });
        setReady(it);
      },
      (error: unknown) => void (signal.aborted || setFailed(whyOf(error))),
    );
    return () => stop.abort();
  }, []);
  return (
    <div className="cinema-page">
      <Bar at="cinema" />
      {ready ? (
        <Stages {...ready} which={which} />
      ) : (
        <main className="cinema is-loading">
          {failed ? (
            <div>
              <p className="wrong">{failed}</p>
              <a href={linkTo("tournament", which.week)}>To the tournament</a>
            </div>
          ) : (
            <Playing lines={lines} />
          )}
        </main>
      )}
    </div>
  );
}

function Playing({ lines }: { lines: readonly (Line | null)[] }) {
  if (lines.every((it) => it?.is !== "progress")) return <LoadingPart what={lines.some((it) => it?.is === "loading") ? "Getting the simulation ready. The first time it downloads about 8 MB" : "Setting the stage"} isBig />;
  return (
    <div className="plays" role="status">
      <h1>Your browser plays both runs</h1>
      {lines.map((line, at) => {
        const { killed = 0, left = 1, seconds = 0 } = line?.is === "progress" ? line : {};
        return (
          <div key={at}>
            <progress max={Math.max(1, killed + left)} value={killed} aria-label={`Foes killed by the ${at === 0 ? "first" : "second"} team`} />
            <p className="quiet number">{`${killed} of ${killed + left} foes after ${clockOf(seconds)}`}</p>
          </div>
        );
      })}
    </div>
  );
}

function Stages({ game, race, sides, lands, which }: Ready & { which: WhichRace }) {
  const box = useRef<HTMLElement>(null);
  const shows = useRef<(Show | null)[]>([null, null]);
  const [, change] = useReducer((it: number) => it + 1, 0);
  const lead = useMemo(
    () =>
      new Playback(Math.max(...sides.map(({ film }) => endOfFilm(film))), (now, isHurrying) =>
        // Only if nothing happens in both of them
        Math.min(...shows.current.map((it) => it?.paceAt(now, isHurrying) ?? 1)),
      ),
    [],
  );
  usePlayback(lead);
  useEffect(() => {
    if (!matchMedia("(prefers-reduced-motion: reduce)").matches) lead.change({ plays: true });
    let [frame, before, told] = [0, 0, 0];
    const step = (time: number) => {
      frame = requestAnimationFrame(step);
      const isMoving = lead.step(before === 0 ? 16 : time - before);
      before = time;
      if (!isMoving || (time - told < EACH && lead.plays)) return;
      told = time;
      change();
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, []);
  const isOver = lead.now >= lead.end;
  useEffect(() => void (isOver && race.isLast && which.round === 2 && seeFinal(which.week)), [isOver]);
  const close = linkTo("tournament", which.week);
  return (
    <main className="cinema race" ref={box}>
      <div className="sides">
        {sides.map((side, at) => (
          <Stage key={at} at={at as 0 | 1} {...side} game={game} lands={lands} lead={lead} won={race.before[at]!} put={(it) => void (shows.current[at] = it)} />
        ))}
        {isOver && <End race={race} sides={sides} which={which} again={() => lead.toggle()} close={close} />}
      </div>
      <Controls lead={lead} shows={shows.current} sides={sides} box={box} which={which} close={close} />
    </main>
  );
}

function Stage({ at, film, by, game, lands, lead, won, put }: Side & { at: 0 | 1; game: Game; lands: ReadonlyMap<number, Land>; lead: Playback; won: number; put: (it: Show | null) => void }) {
  const [stage, names] = [useRef<HTMLCanvasElement>(null), useRef<HTMLCanvasElement>(null)];
  const [show, setShow] = useState<Show | null>(null);
  const [failed, setFailed] = useState("");
  const [, change] = useReducer((it: number) => it + 1, 0);
  useEffect(() => {
    let made: Show;
    try {
      made = new Show(game, film, lands, stage.current!, names.current!, () => {}, change, lead);
    } catch (error) {
      return setFailed(whyOf(error));
    }
    setShow(made);
    put(made);
    return () => {
      put(null);
      made.close();
    };
  }, []);
  const isDone = lead.now >= endOfFilm(film);
  // The last foe falls in the moment in which the film ends
  const { killed, of, deaths } = standingAt(film.run, isDone ? Infinity : lead.now);
  return (
    <section className={`stage is-${at === 0 ? "one" : "other"}${show?.isAway ? " is-away" : ""}`} aria-label={film.team.name}>
      <canvas ref={stage} />
      <canvas ref={names} className="names" aria-hidden="true" />
      <div className="shade" aria-hidden="true" />
      <header>
        <div>
          <h1>{film.team.name}</h1>
          <span className="quiet">by {by}</span>
          <span className="won" role="img" aria-label={`${count(won, "game")} won before`}>
            {Array.from({ length: WINS }, (_, it) => (
              <i key={it} className={it < won ? "is-on" : undefined} />
            ))}
          </span>
        </div>
      </header>
      <div className="standing">
        {of !== null && <span className="health" style={{ "--part": `${(100 * killed) / Math.max(1, of)}%` } as CSSProperties} />}
        <p className="number">
          {of === null ? `${killed} foes` : `${killed} of ${of} foes`}
          <span className={deaths > 0 ? "bad" : "quiet"}>{deaths === 0 ? "no deaths" : count(deaths, "death")}</span>
        </p>
      </div>
      {failed && <p className="failed wrong">{failed}</p>}
      {show && (
        <>
          <Bosses show={show} />
          <Members show={show} />
          {isDone ? <Done of={film} /> : <Told show={show} speed={lead.speed} />}
        </>
      )}
    </section>
  );
}

const Members = ({ show }: { show: Show }) => (
  <ul className="members" aria-label="The party">
    {show.cast.party.map((actor) => {
      const health = Math.round(actor.healthAt(show.playback.now));
      const isFollowed = show.followed === actor.id;
      return (
        <li key={actor.id} className={health <= 0 ? "is-dead" : health < 35 ? "is-low" : undefined}>
          <button type="button" aria-pressed={isFollowed} title={isFollowed ? "Back to the director" : `Stay with ${actor.name ?? "this one"}`} onClick={() => (isFollowed ? show.lead("director") : show.lead("follow", actor.id))}>
            <ClassTile of={actor.shape} />
            <span className="health" style={{ "--part": `${health}%` } as CSSProperties}>
              <span className="unseen">{`${actor.name ?? ""}, ${health}% health`}</span>
            </span>
          </button>
        </li>
      );
    })}
  </ul>
);

/** One of them is done, and the other one may still play. */
function Done({ of: { run } }: { of: Film }) {
  const how = outcomeOf(run);
  return (
    <p className={`line ${isSuccess(run) ? "good" : "bad"}`} role="status">
      <Sign of={isSuccess(run) ? "star" : "close"} size={15} />
      {isSuccess(run) ? `Done after ${clockOf(how.seconds)}` : `Lost after ${clockOf(how.seconds)}`}
    </p>
  );
}

/** What a run counts, and why. */
function Sum({ of: { run, team } }: { of: Film }) {
  const how = outcomeOf(run);
  const more = [clockOf(how.seconds), how.deaths > 0 ? `${count(how.deaths, "death")}` : "no deaths", ...(how.isCleared ? [] : ["lost"]), ...(how.left > 0 ? [`${count(how.left, "foe")} left`] : [])];
  return (
    <div>
      <span>{team.name}</span>
      <b className="number">{clockOf(costOfOutcome(how))}</b>
      <small>{more.join(", ")}</small>
    </div>
  );
}

function End({ race, sides, which, again, close }: { race: Race; sides: Ready["sides"]; which: WhichRace; again: () => void; close: string }) {
  const { game, round } = which;
  const winner = winnerOfGame({ one: outcomeOf(sides[0].film.run), other: outcomeOf(sides[1].film.run) });
  const score = race.before.map((it, at) => it + (winner === at + 1 ? 1 : 0));
  // After too many draws the one who was better before the finals goes on
  const best = race.isLast ? (score[1]! > score[0]! ? 2 : 1) : winner;
  const name = best === null ? null : sides[best - 1]!.film.team.name;
  return (
    <div className="card is-end" role="status">
      <p>{race.isLast ? NAME_OF[round] : `Game ${game + 1}`}</p>
      <h2>{name === null ? "Both are as good" : race.isLast ? `${name} won the ${round === 2 ? "tournament" : "duel"}` : `${name} won`}</h2>
      <div className="sums">
        <Sum of={sides[0].film} />
        <strong className="number">{score.join(" : ")}</strong>
        <Sum of={sides[1].film} />
      </div>
      {!race.isLast && (
        <button type="button" className="act" onClick={() => location.assign(linkToRace({ ...which, game: game + 1 }))}>
          Watch the next game
        </button>
      )}
      <button type="button" onClick={again}>
        Watch again
      </button>
      <button type="button" className={race.isLast ? "act" : undefined} onClick={() => location.assign(close)}>
        To the tournament
      </button>
    </div>
  );
}

interface ControlsOf {
  lead: Playback;
  shows: readonly (Show | null)[];
  sides: Ready["sides"];
  box: { readonly current: HTMLElement | null };
  which: WhichRace;
  close: string;
}
function Controls({ lead, shows, sides, box, which, close }: ControlsOf) {
  const [said, setSaid] = useState("");
  /** What lies ahead is not shown, because it would say who wins. */
  const reached = useRef(0);
  reached.current = Math.max(reached.current, lead.now);
  const names = shows[0]?.names;
  const toggle = (what: "names" | "numbers") => shows.forEach((it) => it?.show({ [what]: !names?.[what] }));
  const toggleWhole = () => void (document.fullscreenElement ? document.exitFullscreen() : box.current?.requestFullscreen())?.catch(() => {});
  const copy = () => {
    navigator.clipboard.writeText(location.href).then(() => setSaid("Copied"), () => setSaid("Not allowed"));
    setTimeout(() => setSaid(""), 2_000);
  };
  const press = useRef((_: KeyboardEvent) => {});
  press.current = (event) => {
    const { target, key } = event;
    if (event.ctrlKey || event.metaKey || event.altKey || target instanceof HTMLInputElement || target instanceof HTMLSelectElement || document.querySelector("dialog[open]")) return;
    if (key === " ") {
      // It presses what has the focus
      if (target instanceof HTMLElement && target.matches("button, a")) return;
      lead.toggle();
    } else if (key === "ArrowRight" || key === "ArrowLeft") lead.go(lead.now + (key === "ArrowRight" ? JUMP : -JUMP));
    else if (key === "f") toggleWhole();
    else if (key === "n") toggle("names");
    else return;
    event.preventDefault();
  };
  useEffect(() => {
    const hear = (event: KeyboardEvent) => press.current(event);
    addEventListener("keydown", hear);
    return () => removeEventListener("keydown", hear);
  }, []);
  const go = (event: PointerEvent<HTMLDivElement>) => {
    const { left, width } = event.currentTarget.getBoundingClientRect();
    lead.go(Math.min(lead.end, Math.max(0, ((event.clientX - left) / width) * lead.end)));
  };
  const percent = (t: number) => `${(100 * t) / lead.end}%`;
  return (
    <section className="controls" aria-label="Film">
      <div
        className="lanes"
        role="slider"
        tabIndex={0}
        aria-label="Time of both films"
        aria-valuemin={0}
        aria-valuemax={Math.round(lead.end / 1_000)}
        aria-valuenow={Math.round(lead.now / 1_000)}
        aria-valuetext={clock(lead.now)}
        onPointerDown={(event) => {
          event.currentTarget.setPointerCapture(event.pointerId);
          go(event);
        }}
        onPointerMove={(event) => event.buttons === 1 && go(event)}
      >
        {shows.map((show, at) => (
          <div key={at} className={at === 0 ? "lane is-one" : "lane is-other"}>
            <span className="gone" style={{ width: percent(Math.min(reached.current, endOfFilm(sides[at]!.film))) }} />
            {show?.moments
              .filter((it) => it.t <= reached.current && (it.is === "boss-died" || it.is === "member-died" || it.is === "won" || it.is === "lost" || it.is === "goal"))
              .map((it, i) => (
                <span key={i} className={`mark ${MARKS[it.is].how}`} style={{ left: percent(it.t) }} title={it.text}>
                  <Sign of={MARKS[it.is].sign} size={11} />
                </span>
              ))}
          </div>
        ))}
        <span className="needle" style={{ left: percent(lead.now) }} />
      </div>
      <div className="row">
        <button type="button" className="act icon-only" onClick={() => lead.toggle()} aria-label={lead.plays ? "Pause" : "Play"} title={lead.plays ? "Pause (Space)" : "Play (Space)"}>
          <Sign of={lead.plays ? "pause" : "play"} />
        </button>
        <span className="time number">{clock(lead.now)}</span>
        <label>
          <span className="quiet">Speed</span>
          <select value={lead.speed} onChange={(event) => lead.change({ speed: Number(event.target.value) })}>
            {SPEEDS.map((it) => (
              <option key={it} value={it}>
                {it}×
              </option>
            ))}
          </select>
        </label>
        <button type="button" className="ghost" aria-pressed={lead.isHurrying} onClick={() => lead.change({ isHurrying: !lead.isHurrying })} title="Faster when neither of them fights">
          Hurry between fights
        </button>
        <span className="last" />
        <span className="quiet about-game">{`${NAME_OF[which.round]}, game ${which.game + 1}`}</span>
        <button type="button" className="ghost" aria-pressed={names?.names ?? true} onClick={() => toggle("names")} title="Names and health (N)">
          Names
        </button>
        <button type="button" className="ghost" aria-pressed={names?.numbers ?? true} onClick={() => toggle("numbers")} title="Damage and healing over everybody">
          Numbers
        </button>
        <button type="button" className="ghost" onClick={copy} title="Whoever opens it sees the same game">
          <Sign of="link" /> <span aria-live="polite">{said || "Copy link"}</span>
        </button>
        <button type="button" className="ghost icon-only" onClick={toggleWhole} aria-label="Whole screen" title="Whole screen (F)">
          <Sign of="fit" />
        </button>
        <a className="button" href={close}>
          Tournament
        </a>
      </div>
    </section>
  );
}
