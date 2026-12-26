// Lets the team play on a map, and shows how far it is.

import { useRef, useState } from "preact/hooks";
import type { Game } from "./numbers";
import { Results } from "./results";
import { mistakes, weakness } from "./rules";
import { clock, count, HIGHEST_SEED, isCleared, MOST_RUNS, simulate, type Ground, type Run } from "./runs";
import type { Team } from "./team";
import { Choose } from "./ui";

/** One press of the button: some runs of one team on one map. */
export interface Session {
  number: number;
  team: Team;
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
  /** For the simulations of others on the same server. */
  isWaiting: boolean;
  isOver: boolean;
}

const MOST_KEPT = 12;

export interface Simulations {
  sessions: Session[];
  running: boolean;
  start: (team: Team, runs: number, seed: number) => void;
  stop: () => void;
}

export function useSimulations(game: Game): Simulations {
  const [sessions, setSessions] = useState<Session[]>([]);
  const playing = useRef<AbortController | null>(null);
  const next = useRef(1);
  const running = sessions[0] !== undefined && !sessions[0].isOver;

  const start = (team: Team, wanted: number, seed: number) => {
    playing.current?.abort();
    const stop = new AbortController();
    playing.current = stop;
    const number = next.current++;
    const map = game.facts.maps.find((it) => it.id === team.map)?.name ?? `Map ${team.map}`;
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
      isWaiting: false,
      isOver: false,
    };
    setSessions((all) => [begun, ...all].slice(0, MOST_KEPT));
    const change = (how: (session: Session) => Partial<Session>) =>
      setSessions((all) => all.map((it) => (it.number === number ? { ...it, ...how(it) } : it)));
    const over = (error: string | null) =>
      change((it) => ({ isOver: true, playing: {}, error: it.error ?? error }));
    simulate(
      game,
      team,
      { runs: wanted, seed },
      (line) => {
        if (line.is === "map") change(() => ({ ground: line, isWaiting: false }));
        else if (line.is === "waiting") change(() => ({ isWaiting: true }));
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
        {session.isWaiting
          ? "Other simulations are playing on this server. Yours begins when they are over."
          : `${session.runs.length} of ${count(session.wanted, "run")} done.`}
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
  const map = game.facts.maps.find((it) => it.id === team.map);
  const foes = map?.foes.reduce((all, it) => all + it.count, 0) ?? 0;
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
          simulations.start(team, runs, seed);
        }}
      >
        <Choose
          label="Map"
          value={String(team.map)}
          groups={[{ choices: game.facts.maps.map(({ id, name }) => ({ value: String(id), text: name })) }]}
          choose={(id) => change({ ...team, map: Number(id) })}
        />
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
        {map && (
          <p class="quiet">
            About {count(foes, "foe")} in hard mode, among them{" "}
            {map.foes
              .slice(0, 5)
              .map((it) => it.name)
              .join(", ")}
            . The party goes out to kill all of them.
          </p>
        )}
      </form>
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
                <th class="number">Cleared</th>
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
      {session && session.runs.length > 0 && <Results key={session.number} game={game} session={session} open={open} share={share} />}
      {sessions.length === 0 && (
        <p class="empty">
          Press Simulate to see how {team.name} does here: whether it clears the map, what each skill is good for, who dies and why.
        </p>
      )}
    </div>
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
        {runs.length > 0 ? `${runs.filter(isCleared).length} of ${runs.length}` : "Not over yet"}
      </td>
      <td class="number">{runs.length > 0 ? clock(mean((it) => it.seconds) * 1_000) : ""}</td>
      <td class="number">{runs.length > 0 ? `${Math.round(mean((it) => (100 * it.killed) / Math.max(1, it.killed + it.left)))}%` : ""}</td>
      <td class="number">{runs.length > 0 ? Math.round(deaths * 10) / 10 : ""}</td>
    </tr>
  );
}
