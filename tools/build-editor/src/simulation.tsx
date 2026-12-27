// Lets the team play on a map, and shows how far it is.

import { useRef, useState } from "preact/hooks";
import { simulateHere } from "./browser";
import { capital, type Game } from "./numbers";
import { Results } from "./results";
import { mistakes, weakness } from "./rules";
import type { GameMap } from "./facts";
import { clock, count, HIGHEST_SEED, isSuccess, lengthOf, listOf, MOST_RUNS, simulate, type Ground, type Run } from "./runs";
import { MODES, type Mode, type Team } from "./team";
import { Choose } from "./ui";

/** Where a simulation is played. Both give the same runs. */
export type Where = "server" | "browser";

/** One press of the button: some runs of one team on one map. */
export interface Session {
  number: number;
  where: Where;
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
  /** The simulations of others on the same server, or the files that the browser needs. */
  waitsFor: "others" | "files" | null;
  isOver: boolean;
  /** Milliseconds that it took. Nothing until it is over. */
  took: number | null;
}

const MOST_KEPT = 12;
const WORDS_OF_MODE: Record<Mode, string> = { normal: "normal mode", hard: "hard mode" };

export interface Simulations {
  sessions: Session[];
  running: boolean;
  start: (team: Team, runs: number, seed: number, where?: Where) => void;
  stop: () => void;
}

export function useSimulations(game: Game): Simulations {
  const [sessions, setSessions] = useState<Session[]>([]);
  const playing = useRef<AbortController | null>(null);
  const next = useRef(1);
  const running = sessions[0] !== undefined && !sessions[0].isOver;

  const start = (team: Team, wanted: number, seed: number, where: Where = "server") => {
    playing.current?.abort();
    const stop = new AbortController();
    playing.current = stop;
    const number = next.current++;
    const map = `${game.facts.maps.find((it) => it.id === team.map)?.name ?? `Map ${team.map}`} in ${WORDS_OF_MODE[team.mode]}`;
    const begun: Session = {
      number,
      where,
      team,
      map,
      wanted,
      first: seed,
      ground: null,
      runs: [],
      playing: {},
      missing: null,
      error: null,
      waitsFor: null,
      isOver: false,
      took: null,
    };
    const pressed = performance.now();
    setSessions((all) => [begun, ...all].slice(0, MOST_KEPT));
    const change = (how: (session: Session) => Partial<Session>) =>
      setSessions((all) => all.map((it) => (it.number === number ? { ...it, ...how(it) } : it)));
    const over = (error: string | null) =>
      change((it) => ({ isOver: true, playing: {}, error: it.error ?? error, took: performance.now() - pressed }));
    const play = where === "browser" ? simulateHere : simulate;
    play(
      game,
      team,
      { runs: wanted, seed },
      (line) => {
        if (line.is === "map") change(() => ({ ground: line, waitsFor: null }));
        else if (line.is === "waiting") change(() => ({ waitsFor: "others" }));
        else if (line.is === "loading") change(() => ({ waitsFor: "files" }));
        else if (line.is === "progress") change((it) => ({ playing: { ...it.playing, [line.seed]: line } }));
        else if (line.is === "run") {
          change((it) => {
            const { [line.seed]: _, ...others } = it.playing;
            return { playing: others, runs: [...it.runs, line].sort((a, b) => a.seed - b.seed) };
          });
        } else if (line.is === "end") change(() => ({ missing: line.missing }));
        else change(() => ({ error: line.error }));
      },
      stop.signal,
    ).then(
      () => over(null),
      (error: unknown) => {
        if (stop.signal.aborted) return over("Stopped.");
        const why = error instanceof Error ? error.message : String(error);
        if (where === "browser") return over(`The simulation in the browser failed. ${why}`);
        over(`The build editor lost its server (${why}). Start it again, and reload this page.`);
      },
    );
  };
  return { sessions, running, start, stop: () => playing.current?.abort() };
}

function Playing({ session, stop }: { session: Session; stop: () => void }) {
  const now = Object.entries(session.playing);
  return (
    <section class="playing" aria-live="polite">
      <div class="line">
        <h3>
          {session.team.name} plays on {session.map}
        </h3>
        <button type="button" onClick={stop}>
          Stop
        </button>
      </div>
      <p>
        {session.waitsFor === "others" && "Other simulations are playing on this server. Yours begins when they are over."}
        {session.waitsFor === "files" && "The browser gets the simulation ready. The first time it downloads about 8 MB."}
        {session.waitsFor === null && `${session.runs.length} of ${count(session.wanted, "run")} done.`}
      </p>
      <ul>
        {now.map(([seed, { seconds, killed, left }]) => (
          <li key={seed}>
            <progress max={killed + left} value={killed} aria-label={`Foes killed in run ${Number(seed) - session.first + 1}`} />
            <span>
              {killed} of {killed + left} foes after {clock(seconds * 1_000)}
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}

export function Simulation(props: {
  game: Game;
  team: Team;
  change: (team: Team) => void;
  simulations: Simulations;
  open: (team: Team) => void;
  share: (session: Session) => void;
}) {
  const { game, team, change, simulations, open, share } = props;
  const [runs, setRuns] = useState(simulations.sessions[0]?.wanted ?? 3);
  const [seed, setSeed] = useState(simulations.sessions[0]?.first ?? 0);
  const [chosen, setChosen] = useState<number | null>(null);
  const { maps } = game.facts;
  const map = maps.find((it) => it.id === team.map);
  const choices = (isMission: boolean) =>
    maps.filter((it) => it.isMission === isMission).map(({ id, name }) => ({ value: String(id), text: name }));
  const wrong = team.members.flatMap((it) => mistakes(game, it).map((text) => `${it.name}: ${text}`));
  const less = team.members.flatMap((it) => {
    const { ranks } = game.numbers(team, it);
    return [it.main, it.off].flatMap((held) => (held && weakness(game, held, ranks)) ?? []).map((text) => `${it.name}: ${text}`);
  });
  const { sessions, running } = simulations;
  const session = sessions.find((it) => it.number === chosen) ?? sessions[0];

  return (
    <div class="simulation">
      <h2>Simulation</h2>
      <form
        class="begin"
        onSubmit={(event) => {
          event.preventDefault();
          setChosen(null);
          const isHere = event.submitter instanceof HTMLButtonElement && event.submitter.value === "browser";
          simulations.start(team, runs, seed, isHere ? "browser" : "server");
        }}
      >
        <Choose
          label="Map or mission"
          value={String(team.map)}
          groups={[
            { name: "Missions", choices: choices(true) },
            { name: "Maps to clear", choices: choices(false) },
          ]}
          choose={(id) => change({ ...team, map: Number(id) })}
        />
        <div class="modes" role="group" aria-label="Mode">
          {MODES.map((it) => (
            <button key={it} type="button" aria-pressed={team.mode === it} onClick={() => change({ ...team, mode: it })}>
              {capital(WORDS_OF_MODE[it])}
            </button>
          ))}
        </div>
        <label>
          <span>Runs</span>
          <input
            type="number"
            min={1}
            max={MOST_RUNS}
            value={runs}
            onChange={(event) => setRuns(Math.min(MOST_RUNS, Math.max(1, Math.round(Number(event.currentTarget.value)) || 1)))}
          />
        </label>
        <label title="The same number always gives the same runs. Another one gives others.">
          <span>Chance</span>
          <input
            type="number"
            min={0}
            max={HIGHEST_SEED}
            value={seed}
            onChange={(event) => setSeed(Math.min(HIGHEST_SEED, Math.max(0, Math.round(Number(event.currentTarget.value)) || 0)))}
          />
        </label>
        <button type="submit" class="act" disabled={running}>
          {running ? "Simulating" : "Simulate"}
        </button>
        <button
          type="submit"
          value="browser"
          disabled={running}
          title="New, to try it out: this device plays the same runs by itself, and the server does nothing."
        >
          Simulate in the browser
        </button>
        {map ? (
          <About map={map} mode={team.mode} />
        ) : (
          <p class="quiet">This map cannot be simulated, because too little is known about it. Choose another one.</p>
        )}
      </form>
      {map?.party && team.members.length > map.party && (
        <div class="mistakes">
          <p>
            Only {map.party} can go into {map.name}, and this team has {team.members.length}. The simulation plays it all the same.
          </p>
        </div>
      )}
      {wrong.length > 0 && (
        <div class="mistakes">
          <p>The game would not allow this team. The simulation plays it all the same.</p>
          <ul>
            {wrong.map((it) => (
              <li key={it}>{it}</li>
            ))}
          </ul>
        </div>
      )}
      {less.length > 0 && (
        <details class="less">
          <summary>{count(less.length, "thing")} in the hands of this team {less.length === 1 ? "is" : "are"} weaker, because a rank is missing</summary>
          <ul>
            {less.map((it) => (
              <li key={it}>{it}</li>
            ))}
          </ul>
        </details>
      )}
      {sessions.length > 1 && (
        <section class="earlier">
          <h3>Compare</h3>
          <table>
            <thead>
              <tr>
                <th>Team</th>
                <th>Map</th>
                <th class="number">Success</th>
                <th class="number">Time</th>
                <th class="number">Killed</th>
                <th class="number">Deaths</th>
              </tr>
            </thead>
            <tbody>
              {sessions.map((it) => (
                <Earlier key={it.number} session={it} isShown={it === session} show={() => setChosen(it.number)} />
              ))}
            </tbody>
          </table>
        </section>
      )}
      {session && !session.isOver && <Playing session={session} stop={simulations.stop} />}
      {session?.error && (
        <p class="wrong" role="alert">
          {session.error}
        </p>
      )}
      {session?.took && session.runs.length > 0 && (
        <p class="quiet">
          {session.where === "browser" ? "Played in the browser" : "Played by the server"} in {Math.round(session.took / 100) / 10} seconds.
        </p>
      )}
      {session && session.runs.length > 0 && <Results key={session.number} game={game} session={session} open={open} share={share} />}
      {sessions.length === 0 && (
        <p class="empty">
          Press Simulate to see how {team.name} does here: whether it {map?.isMission ? "wins the mission" : "clears the map"}, what
          each skill is good for, who dies and why.
        </p>
      )}
    </div>
  );
}

/** Who is there in this mode, what the party has to do, and what of it nobody knows for sure. */
function About({ map, mode }: { map: GameMap; mode: Mode }) {
  const { foes, isSeenInOther, rewards } = map.modes[mode];
  const all = foes.reduce((sum, it) => sum + it.count, 0);
  const some = Object.fromEntries(foes.map((it) => [it.name, it.count]));
  return (
    <p class="quiet">
      {map.isMission ? (
        <>
          The party plays the mission by its goals. {all > 1 ? `Its foes: ${listOf(some, 5)}.` : ""}{" "}
          {rewards && (
            <>
              Won in less than {clock(rewards.masterBelow * 1_000)} it gives the master’s reward, and in less than{" "}
              {clock(rewards.expertBelow * 1_000)} the expert’s.
            </>
          )}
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
    <tr class={isShown ? "shown" : ""}>
      <td>
        <button type="button" class="plain" aria-pressed={isShown} onClick={show}>
          {session.team.name}
        </button>
      </td>
      <td>{session.map}</td>
      <td class="number">
        {runs.length > 0 ? `${runs.filter(isSuccess).length} of ${runs.length}` : "Not over yet"}
      </td>
      <td class="number">{runs.length > 0 ? clock(mean(lengthOf) * 1_000) : ""}</td>
      <td class="number">{runs.length > 0 ? `${Math.round(mean((it) => (100 * it.killed) / Math.max(1, it.killed + it.left)))}%` : ""}</td>
      <td class="number">{runs.length > 0 ? Math.round(deaths * 10) / 10 : ""}</td>
    </tr>
  );
}
