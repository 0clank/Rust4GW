// Lets the team play on a map, and shows how far it is.

import { Component, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Field } from "../site/field";
import { LoadingPart } from "../site/loading";
import { linkToFilm } from "../cinema/link";
import { filmOf, keepFilm } from "../cinema/play";
import { isPhone, simulateHere } from "./browser";
import { teamOfFarm } from "./farms";
import { type Game } from "./numbers";
import { capital } from "../site/words";
import { nameOfPlace, placeOf } from "./places";
import { Results } from "./results";
import type { Warnings } from "./rules";
import type { GameMap } from "./facts";
import { clock, count, HIGHEST_SEED, isSuccess, lengthOf, listOf, MOST_RUNS, simulate, type Ground, type Run } from "./runs";
import { keepSession, keptSessions, MOST_SESSIONS, type Often } from "./store";
import { MODES, type Mode, type Team } from "./team";
import { Choose } from "./ui";

/** One press of the button: some runs of one team on one map. */
export interface Session {
  /** Milliseconds since 1970, so that a later one is always higher, also after the page was closed. */
  number: number;
  team: Team;
  /** "Jaya Bluffs in normal mode". */
  map: string;
  wanted: number;
  /** The seed of the first run. Each one has the next. */
  first: number;
  ground: Ground | null;
  runs: Run[];
  /** How far each run is that is not over yet, by its seed. */
  playing: Record<number, { seconds: number; killed: number; left: number }>;
  /** What the simulation does not know, by what it is. Nothing until it is over. */
  missing: Record<string, string[]> | null;
  error: string | null;
  /** The browser does not have all files yet. */
  isLoading: boolean;
  isOver: boolean;
  /** Milliseconds that it took. Nothing until it is over. */
  took: number | null;
  /** Its runs can be watched in 3D at once. Older ones do not say it. */
  isFilmed?: boolean;
}

/** Runs that are read again when the page is opened. */
const RUNS_BROUGHT = { phone: 10, computer: 60 };
const WORDS_OF_MODE: Record<Mode, string> = { normal: "normal mode", hard: "hard mode" };

export interface Simulations {
  sessions: Session[];
  running: boolean;
  start: (team: Team, often: Often) => void;
  stop: () => void;
}

export function useSimulations(game: Game): Simulations {
  const [sessions, setSessions] = useState<Session[]>([]);
  const playing = useRef<AbortController | null>(null);
  const last = useRef(0);
  const running = sessions[0] !== undefined && !sessions[0].isOver;

  // Those from before the page was opened
  const written = useRef(new Map<number, string>());
  const stateOf = ({ runs, isOver }: Session) => `${runs.length} ${isOver}`;
  useEffect(() => {
    let isGone = false;
    const bring = async () => {
      for await (const session of keptSessions(game.basics, isPhone() ? RUNS_BROUGHT.phone : RUNS_BROUGHT.computer)) {
        if (isGone) return;
        written.current.set(session.number, stateOf(session));
        setSessions((all) => (all.some((it) => it.number === session.number) ? all : [...all, session].sort((a, b) => b.number - a.number).slice(0, MOST_SESSIONS)));
      }
    };
    void bring();
    return () => void (isGone = true);
  }, []);
  // Each run that is over is kept at once
  useEffect(() => {
    for (const session of sessions) {
      if (session.runs.length === 0 || written.current.get(session.number) === stateOf(session)) continue;
      written.current.set(session.number, stateOf(session));
      void keepSession(session);
    }
  }, [sessions]);

  const isHere = game.facts.plays === "browser";

  const start = (team: Team, { runs: wanted, seed, isFilmed }: Often) => {
    playing.current?.abort();
    const stop = new AbortController();
    playing.current = stop;
    const number = Math.max(Date.now(), last.current + 1);
    last.current = number;
    const map = `${placeOf(game, team)?.farm?.map ?? nameOfPlace(game, team)} in ${WORDS_OF_MODE[team.mode]}`;
    const begun: Session = {
      number,
      team,
      map,
      wanted,
      first: seed,
      ground: null,
      runs: [],
      playing: {},
      missing: null,
      error: null,
      isLoading: false,
      isOver: false,
      took: null,
      isFilmed,
    };
    const played = new Map<number, Run>();
    const pressed = performance.now();
    setSessions((all) => [begun, ...all].slice(0, MOST_SESSIONS));
    const change = (how: (session: Session) => Partial<Session>) =>
      setSessions((all) => all.map((it) => (it.number === number ? { ...it, ...how(it) } : it)));
    const over = (error: string | null) =>
      change((it) => ({ isOver: true, playing: {}, error: it.error ?? error, took: performance.now() - pressed }));
    const play = isHere ? simulateHere : simulate;
    play(
      game,
      team,
      { runs: wanted, seed, film: isFilmed },
      (line) => {
        if (line.is === "map") change(() => ({ ground: line, isLoading: false }));
        else if (line.is === "loading") change(() => ({ isLoading: true }));
        else if (line.is === "progress") change((it) => ({ playing: { ...it.playing, [line.seed]: line } }));
        else if (line.is === "run") {
          if (isFilmed) played.set(line.seed, line);
          change((it) => {
            const { [line.seed]: _, ...others } = it.playing;
            return { playing: others, runs: [...it.runs, line].sort((a, b) => a.seed - b.seed) };
          });
        } else if (line.is === "film") {
          const run = played.get(line.seed);
          played.delete(line.seed);
          // Without it the cinema plays the run once more
          if (run) linkToFilm(game, team, run.seed, run).then((link) => keepFilm(link, filmOf(game, team, run, line)), console.error);
        } else if (line.is === "end") change(() => ({ missing: line.missing }));
        else if (line.is === "failed") change(() => ({ error: line.error }));
      },
      stop.signal,
    ).then(
      () => over(null),
      (error: unknown) => {
        if (stop.signal.aborted) return over("Stopped.");
        const why = error instanceof Error ? error.message : String(error);
        if (isHere) return over(`The simulation failed. ${why}`);
        over(`The build editor lost its server (${why}). Start it again, and reload this page.`);
      },
    );
  };
  return { sessions, running, start, stop: () => playing.current?.abort() };
}

function Playing({ session, stop }: { session: Session; stop: () => void }) {
  const now = Object.entries(session.playing);
  return (
    <div className="playing" aria-live="polite">
      <div className="line">
        <h3>Playing on {session.map}</h3>
        <button type="button" onClick={stop}>
          Stop
        </button>
      </div>
      {session.isLoading ? <LoadingPart what="Getting the simulation ready. The first time it downloads about 8 MB." /> : <p className="quiet">{`${session.runs.length} of ${count(session.wanted, "run")} done.`}</p>}
      <ul>
        {now.map(([seed, { seconds, killed, left }]) => (
          <li key={seed}>
            <span>Run {Number(seed) - session.first + 1}</span>
            <progress max={killed + left} value={killed} aria-label={`Foes killed in run ${Number(seed) - session.first + 1}`} />
            <span className="number">
              {killed} of {killed + left} foes after {clock(seconds * 1_000)}
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** What to play: the map, mission or farm, the mode, how often, and with which chance. */
export function Setup(props: {
  game: Game;
  team: Team;
  change: (team: Team) => void;
  runs: number;
  setRuns: (runs: number) => void;
  seed: number;
  setSeed: (seed: number) => void;
  say: (text: string) => void;
}) {
  const { game, team, change, runs, setRuns, seed, setSeed, say } = props;
  const { maps } = game.facts;
  const map = placeOf(game, team);
  const valueOf = ({ id, name, farm }: GameMap) => (farm ? name : String(id));
  const choices = (all: GameMap[]) => all.map((it) => ({ value: valueOf(it), text: it.name }));
  const choose = (value: string | null) => {
    const next = maps.find((it) => valueOf(it) === value);
    if (!next) return;
    if (!next.farm) return change({ ...team, map: next.id, farm: null });
    // Its bot knows only its own party
    change(teamOfFarm(game, next, next.farm));
    say(`This is the party that the bot ${next.name} asks for, and you can change it. Undo brings back the team that was open before.`);
  };
  const farms = maps.filter((it) => it.farm);
  return (
    <div className="setup">
      <Choose
        label="What to play"
        value={team.farm ?? String(team.map)}
        groups={[
          ...(farms.length > 0 ? [{ name: "Farms", choices: choices(farms) }] : []),
          { name: "Missions", choices: choices(maps.filter((it) => it.isMission)) },
          { name: "Maps to clear", choices: choices(maps.filter((it) => !it.isMission && !it.farm)) },
        ]}
        choose={choose}
      />
      <Choose
        label="Mode"
        value={team.mode}
        groups={[{ choices: MODES.map((it) => ({ value: it, text: capital(WORDS_OF_MODE[it]) })) }]}
        choose={(mode) => change({ ...team, mode: mode as Mode })}
      />
      <label className="choose">
        <span>Runs</span>
        <Field
          type="number"
          min={1}
          max={MOST_RUNS}
          value={runs}
          write={(text) => setRuns(Math.min(MOST_RUNS, Math.max(1, Math.round(Number(text)) || 1)))}
        />
      </label>
      <label className="choose" title="The same number always gives the same runs. Another one gives others.">
        <span>Chance</span>
        <Field
          type="number"
          min={0}
          max={HIGHEST_SEED}
          value={seed}
          write={(text) => setSeed(Math.min(HIGHEST_SEED, Math.max(0, Math.round(Number(text)) || 0)))}
        />
      </label>
      {map ? (
        <About map={map} mode={team.mode} />
      ) : (
        <p className="quiet">This map cannot be simulated, because too little is known about it. Choose another one.</p>
      )}
    </div>
  );
}

export function WarningList({ wrong, less }: Warnings) {
  const list = (all: string[]) => (
    <ul>
      {all.map((it) => (
        <li key={it}>{it}</li>
      ))}
    </ul>
  );
  return (
    <>
      {wrong.length > 0 && (
        <div className="mistakes">
          <p>The game would not allow this team. The simulation plays it all the same.</p>
          {list(wrong)}
        </div>
      )}
      {less.length > 0 && (
        <div className="less">
          <p>
            {count(less.length, "thing")} in the hands of this team {less.length === 1 ? "is" : "are"} weaker, because a rank is missing.
          </p>
          {list(less)}
        </div>
      )}
    </>
  );
}

export function Simulation(props: {
  game: Game;
  team: Team;
  simulations: Simulations;
  /** The one that is shown. */
  session: Session | undefined;
  show: (session: number) => void;
  open: (team: Team) => void;
  /** The fields, where there is no room for them in the head of the page. */
  setup: ReactNode;
  warnings: Warnings;
  /** Runs are recorded in 3D, so one can also watch those from before. */
  isFilmed: boolean;
}) {
  const { game, team, simulations, session, show, open, setup, warnings, isFilmed } = props;
  const { sessions } = simulations;
  const map = placeOf(game, team);
  // A team that was kept is the same one, but not the same object
  const isOpen = useMemo(() => session !== undefined && (session.team === team || JSON.stringify(session.team) === JSON.stringify(team)), [session?.team, team]);
  const isPlaying = session && !session.isOver;
  const before = (
    <>
      {setup && (
        <details key={`${session === undefined}`} className="again" open={!session}>
          <summary>
            {nameOfPlace(game, team)} in {WORDS_OF_MODE[team.mode]}
          </summary>
          {setup}
        </details>
      )}
      {isPlaying && <Playing session={session} stop={simulations.stop} />}
      {session?.error && (
        <p className="wrong" role="alert">
          {session.error}
        </p>
      )}
    </>
  );
  const after = sessions.length > 1 && (
    <section className="earlier">
      <h3>Compare</h3>
      <table>
        <thead>
          <tr>
            <th>Team and map</th>
            <th className="number">Success</th>
            <th className="number">Time</th>
            <th className="number">Killed</th>
            <th className="number">Deaths</th>
          </tr>
        </thead>
        <tbody>
          {sessions.map((it) => (
            <Earlier key={it.number} session={it} isShown={it === session} show={() => show(it.number)} />
          ))}
        </tbody>
      </table>
    </section>
  );
  if (session && session.runs.length > 0) {
    return (
      <Shown key={session.number} instead={(why) => <Broken why={why} before={before} after={after} />}>
        <Results game={game} session={session} isOpen={isOpen} isWatched={isFilmed || session.isFilmed === true} open={open} before={before} after={after} />
      </Shown>
    );
  }
  return (
    <main className="results is-empty">
      <section className="pane result">
        <div className="body">
          {before}
          {!session && (
            <>
              <h2>No simulation yet</h2>
              <p>
                Press Simulate to see how {team.name} does on {map?.farm?.map ?? map?.name ?? "a map"}: whether it{" "}
                {map?.isMission ? "wins the mission" : map?.farm ? "kills its foes" : "clears the map"}, what each skill is good for, who dies and why.
              </p>
              {!setup && map && <About map={map} mode={team.mode} />}
            </>
          )}
          <WarningList {...warnings} />
          {after}
        </div>
      </section>
    </main>
  );
}

/** A result that was kept may be from a page that was made differently. Then only the result is missing, and not the whole page. */
class Shown extends Component<{ children: ReactNode; instead: (why: string) => ReactNode }, { error: unknown }> {
  override state = { error: null as unknown };
  static getDerivedStateFromError = (error: unknown) => ({ error });
  override render() {
    const { error } = this.state;
    return error === null ? this.props.children : this.props.instead(error instanceof Error ? error.message : String(error));
  }
}

function Broken({ why, before, after }: { why: string; before: ReactNode; after: ReactNode }) {
  return (
    <main className="results is-empty">
      <section className="pane result">
        <div className="body">
          {before}
          <p className="wrong" role="alert">
            This result cannot be shown any more. Simulate again to get a new one. {why}
          </p>
          {after}
        </div>
      </section>
    </main>
  );
}

/** Who is there in this mode, what the party has to do, and what of it nobody knows for sure. */
function About({ map, mode }: { map: GameMap; mode: Mode }) {
  const { foes, isSeenInOther, rewards } = map.modes[mode];
  const all = foes.reduce((sum, it) => sum + it.count, 0);
  const some = Object.fromEntries(foes.map((it) => [it.name, it.count]));
  return (
    <p className="quiet">
      {map.farm ? (
        <>
          The bot pulls {count(all, "foe")} together in {map.farm.map} and kills them at once: {listOf(some, 5)}. It uses each skill by its place
          on the bar, so change what you like, but keep the order.
        </>
      ) : map.isMission ? (
        <>
          The party plays the mission by its goals. {all > 1 ? `Its foes: ${listOf(some, 5)}.` : ""}{" "}
          {rewards &&
            ("masterAlive" in rewards
              ? `With ${rewards.masterAlive} of those alive whom the party protects it gives the master’s reward, and with ${rewards.expertAlive} the expert’s.`
              : `Won in less than ${clock(rewards.masterBelow * 1_000)} it gives the master’s reward, and in less than ${clock(rewards.expertBelow * 1_000)} the expert’s.`)}
        </>
      ) : (
        <>
          About {count(all, "foe")}: {listOf(some, 5)}. The party goes out to kill all of them.
        </>
      )}
      {isSeenInOther && (
        <>
          {" "}
          They were recorded in {WORDS_OF_MODE[mode === "normal" ? "hard" : "normal"]}. Here they stand at the same places, with the
          levels, health and skills that the wiki has for {WORDS_OF_MODE[mode]}.
        </>
      )}
      {map.onlyPart && ` Not all of this map is known yet: ${map.onlyPart}.`}
    </p>
  );
}

function Earlier({ session, isShown, show }: { session: Session; isShown: boolean; show: () => void }) {
  const { runs } = session;
  const mean = (of: (run: Run) => number) => (runs.length > 0 ? runs.reduce((sum, it) => sum + of(it), 0) / runs.length : 0);
  const deaths = mean((run) => run.members.reduce((sum, it) => sum + it.deaths, 0));
  return (
    <tr className={isShown ? "shown" : ""} onClick={show}>
      <td>
        <button type="button" className="bare" aria-pressed={isShown} onClick={show}>
          {session.team.name}
        </button>
        <span className="quiet">{session.map}</span>
      </td>
      <td className="number">
        {runs.length > 0 ? `${runs.filter(isSuccess).length} of ${runs.length}` : "Not yet"}
      </td>
      <td className="number">{runs.length > 0 ? clock(mean(lengthOf) * 1_000) : ""}</td>
      <td className="number">{runs.length > 0 ? `${Math.round(mean((it) => (100 * it.killed) / Math.max(1, it.killed + it.left)))}%` : ""}</td>
      <td className="number">{runs.length > 0 ? Math.round(deaths * 10) / 10 : ""}</td>
    </tr>
  );
}
