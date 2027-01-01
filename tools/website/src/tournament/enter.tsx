// Where somebody enters a team: this browser plays all runs of the week with it, and then it can be sent in.

import { useEffect, useMemo, useRef, useState } from "react";
import { me } from "../account/me";
import { useDoing } from "../account/sign-in";
import type { Game } from "../build-editor/numbers";
import { readTeam, type Team } from "../build-editor/team";
import { enterContest, withdrawFrom } from "../contest/calls";
import type { Contest, Entering } from "../contest/contest";
import { whyNot } from "../contest/may";
import { playContest } from "../contest/play";
import type { Played } from "../leaderboard/leaderboard";
import { Classes } from "../measured/maps";
import { Shelf } from "../site/kept";
import { linkTo, setNow } from "../site/now";
import type { MapOf } from "../site/data";
import { Sign } from "../site/ui";
import { clock, count, whyOf } from "../site/words";
import { useYours } from "../team-finder/yours";
import { linkToPlace } from "../leaderboard/words";
import { RUNS, timeOf, type Tournament } from "./tournament";
import { resultOf } from "./words";

/** What was played stays in the browser, so that somebody can sign in before it is sent. */
const TRIED = new Shelf<Entering>("tournament.tried", { most: 3, version: 1 });

interface Playing {
  team: Team;
  runs: Played[];
  /** The part of each run that is done, by its seed. */
  parts: Record<number, number>;
  isLoading: boolean;
}

export function Enter({ game, shown, contest, map, maps, again }: { game: Game; shown: Tournament; contest: Contest; map: MapOf | null; maps: readonly MapOf[]; again: () => Promise<unknown> }) {
  const running = useRef<AbortController | null>(null);
  const yours = useYours(game, [], running);
  const teams = useMemo(() => yours.map((it) => ({ ...it, why: whyNot(game, contest, it.team) })), [yours]);
  const [chosen, choose] = useState<Team | null>(null);
  const [playing, setPlaying] = useState<Playing | null>(null);
  const [tried, setTried] = useState<Entering | null>(null);
  const [failed, setFailed] = useState("");
  const [said, setSaid] = useState("");
  const { isBusy, wrong, act } = useDoing();
  const picked = teams.find((it) => it.team === chosen) ?? teams.find((it) => it.where === "open" && !it.why) ?? teams.find((it) => !it.why);
  const { mine } = shown;
  useEffect(() => {
    void TRIED.read(contest.id).then((it) => it && setTried((now) => now ?? it));
    return () => running.current?.abort();
  }, []);

  const play = async (team: Team) => {
    running.current?.abort();
    const stop = new AbortController();
    running.current = stop;
    setFailed("");
    setSaid("");
    setTried(null);
    const runs: Played[] = [];
    const parts: Record<number, number> = {};
    const tell = (isLoading = false) => void (stop.signal.aborted || setPlaying({ team, runs: [...runs], parts: { ...parts }, isLoading }));
    tell(true);
    try {
      const entering = await playContest(
        game,
        contest,
        team,
        {
          played: (run) => {
            runs.push(run);
            tell();
          },
          line: (line) => {
            if (line.is === "progress") parts[line.seed] = line.killed / Math.max(1, line.killed + line.left);
            tell(line.is === "loading");
          },
        },
        stop.signal,
      );
      if (stop.signal.aborted) return;
      setTried(entering);
      void TRIED.keep(contest.id, entering);
    } catch (error) {
      if (!stop.signal.aborted) setFailed(whyOf(error));
    } finally {
      if (running.current === stop) {
        running.current = null;
        setPlaying(null);
      }
    }
  };
  const stop = () => {
    running.current?.abort();
    running.current = null;
    setPlaying(null);
  };
  const send = (entering: Entering) =>
    act(async () => {
      const how = await enterContest({ data: entering });
      setSaid(how === "entered" ? "Your team takes part. Our server plays its runs again in the next hours." : "You have a better team in the tournament already, and that one stays.");
      setTried(null);
      void TRIED.keep(contest.id, { ...entering, runs: [] });
      await again();
    });
  const leave = () =>
    act(async () => {
      if (!confirm("Take your team out of the tournament? You can enter again until Saturday.")) return;
      await withdrawFrom({ data: { contest: contest.id } });
      setSaid("Your team does not take part any more.");
      await again();
    });

  const done = tried && tried.runs.length === RUNS ? tried : null;
  const place = mine && !mine.isRefused ? shown.teams.findIndex((it) => it.isMine) + 1 : 0;
  return (
    <section className="pane enter" aria-label="Your team">
      <div className="head">
        <h2>Your team</h2>
        <small>{`Your browser plays ${RUNS} runs, and then you can enter`}</small>
      </div>
      {mine && (
        <div className={mine.isRefused ? "taking-part is-out" : "taking-part"}>
          <Sign of={mine.isRefused ? "warn" : "check"} size={18} />
          {mine.isRefused ? (
            <p>
              <b>{mine.name}</b> is out, because one of its runs ended differently on our server. Load the page again and enter once more.
            </p>
          ) : (
            <p>
              You take part with <b>{mine.name || "your team"}</b>: {resultOf(timeOf(mine.runs))}
              {place > 0 && `, place ${place} of ${shown.teams.length}`}. You can enter a better one until the end.
            </p>
          )}
          {!mine.isRefused && (
            <button type="button" className="ghost" disabled={isBusy} onClick={() => void leave()}>
              Take it out
            </button>
          )}
        </div>
      )}
      {playing ? (
        <div className="trial" role="status">
          <p>
            <b>{playing.team.name}</b> <span className="quiet">{playing.isLoading ? "Getting the simulation ready. The first time it downloads about 8 MB" : `${playing.runs.length} of ${RUNS} runs played`}</span>
          </p>
          <Runs contest={contest} runs={playing.runs} parts={playing.parts} />
          <div className="row">
            <button type="button" className="button" onClick={stop}>
              Stop
            </button>
          </div>
        </div>
      ) : done ? (
        <Trial of={done} game={game} shown={shown} contest={contest} isBusy={isBusy} send={() => void send(done)} back={() => setTried(null)} />
      ) : (
        <>
          {teams.length === 0 && (
            <p className="empty">
              You have no team in this browser yet. Put one together in the <a href={linkTo("build-editor", null)}>build editor</a>, and it is here when you come back.
            </p>
          )}
          <ul className="choose-one">
            {teams.map(({ team, where, why }) => (
              <li key={`${where} ${team.name}`} className={why ? "is-out" : undefined}>
                <label>
                  <input type="radio" name="team" checked={picked?.team === team} disabled={why !== null} onChange={() => choose(team)} />
                  <b>{team.name}</b>
                  <Classes of={team.members.map((it) => it.profession)} />
                  <small>{why ?? (where === "open" ? "Open in the build editor" : "")}</small>
                </label>
              </li>
            ))}
          </ul>
          <div className="row">
            {picked && (
              <button type="button" className="button is-main" onClick={() => void play(picked.team)}>
                <Sign of="play" size={14} />
                {`Play ${RUNS} runs with ${picked.team.name}`}
              </button>
            )}
            {map && (
              <a className="button" href={linkTo("build-editor", null, { map: map.slug })} onClick={() => setNow({ map: map.slug, mode: contest.mode })}>
                Build a new team
              </a>
            )}
            <a className="button" href={linkToPlace(contest, maps)}>
              Best known teams
            </a>
          </div>
        </>
      )}
      {(failed || wrong) && (
        <p className="says wrong" role="alert">
          {failed || wrong}
        </p>
      )}
      {said && (
        <p className="says good" role="status">
          {said}
        </p>
      )}
    </section>
  );
}

/** One box for each run, in the order of the seeds, so that two teams can be compared run by run. */
function Runs({ contest, runs, parts = {} }: { contest: Contest; runs: readonly Played[]; parts?: Record<number, number> }) {
  return (
    <ol className="runs">
      {contest.seeds.map((seed, at) => {
        const run = runs.find((it) => it.seed === seed);
        const how = !run ? "is-open" : run.isCleared ? "is-won" : "is-lost";
        return (
          <li key={seed} className={how} style={run ? undefined : { "--part": `${100 * (parts[seed] ?? 0)}%` }} title={run && !run.isCleared ? `${count(run.left, "foe")} left` : undefined}>
            <small>{at + 1}</small>
            <b className="number">{!run ? "" : run.isCleared ? clock(run.seconds) : "Lost"}</b>
            {run && <small>{run.deaths === 0 ? "no deaths" : count(run.deaths, "death")}</small>}
          </li>
        );
      })}
    </ol>
  );
}

function Trial({ of, game, shown, contest, isBusy, send, back }: { of: Entering; game: Game; shown: Tournament; contest: Contest; isBusy: boolean; send: () => void; back: () => void }) {
  const { user } = me();
  const team = useMemo(() => readTeam(game.basics, of.team), [of]);
  const { mine } = shown;
  const others = shown.teams.filter((it) => !it.isMine);
  const place = others.filter((it) => contest.better(it.runs, of.runs) <= 0).length + 1;
  const isWorse = mine !== null && !mine.isRefused && contest.better(of.runs, mine.runs) >= 0;
  return (
    <div className="trial">
      <p className="result-of">
        <b className="number">{resultOf(timeOf(of.runs))}</b>
        <span>
          <b>{team?.name ?? of.team.name}</b>
          <span className="quiet">{isWorse ? "Not better than the team with which you take part" : `This would be place ${place} of ${others.length + 1}`}. Deaths and lost runs are in the time.</span>
        </span>
      </p>
      <Runs contest={contest} runs={of.runs} />
      <div className="row">
        {user ? (
          <button type="button" className="button is-main" disabled={isBusy || isWorse} onClick={send}>
            {isBusy ? "Sending it" : mine && !mine.isRefused ? "Enter this team instead" : "Enter this team"}
          </button>
        ) : (
          <a className="button is-main" href="/account">
            Sign in to enter
          </a>
        )}
        <button type="button" className="button" disabled={isBusy} onClick={back}>
          Try another team
        </button>
        {!user && <span className="quiet">Your result stays here while you sign in.</span>}
      </div>
    </div>
  );
}
