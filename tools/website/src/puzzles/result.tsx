// How the five runs went, and the way into the ranking.

import { useEffect, useRef, useState } from "react";
import { me } from "../account/me";
import { useDoing } from "../account/sign-in";
import type { Game } from "../build-editor/numbers";
import { findings, type Run } from "../build-editor/runs";
import type { Team } from "../build-editor/team";
import { linkToFilm } from "../cinema/link";
import { enterContest } from "../contest/calls";
import type { Entering } from "../contest/contest";
import { Sign } from "../site/ui";
import { clock, count } from "../site/words";
import type { Fight, Fought } from "./fight";
import { SEEDS, type Puzzle } from "./puzzles";
import type { Rankings } from "./ranking";
import { byScore, isSolved, scoreOf, type Score } from "./season";
import { solvedIn } from "./solved";
import { exactly, resultOf } from "./words";

/** Reasons that a lost run shows. */
const REASONS = 2;
const MOST_NAME = 40;

interface Props {
  game: Game;
  puzzle: Puzzle;
  contest: string;
  fight: Fight;
  ranking: Rankings;
}

export function Result({ game, puzzle, contest, fight: { fought, isBusy, failed }, ranking }: Props) {
  const box = useRef<HTMLElement>(null);
  // On a phone it is far below the button
  useEffect(() => void box.current?.scrollIntoView({ block: "nearest", behavior: "smooth" }), [isBusy]);
  const runs = fought?.runs ?? [];
  const score = scoreOf(runs.map((it) => it.played));
  const ours = solvedIn(puzzle.slug);
  const isOver = !isBusy && !failed && runs.length === SEEDS.length;
  const beside = !isSolved(score) ? "It is solved when you win all five" : !ours ? "" : score.seconds < ours.seconds ? "Faster than our team!" : `Our team needed ${exactly(ours.seconds)}`;
  return (
    <section ref={box} className="pane fight-result" aria-label="Result">
      <div className="head">
        <h2 role="status">
          {failed ? "It could not be played" : isBusy ? `Fighting, ${runs.length} of ${SEEDS.length} done` : !isOver ? "Stopped" : isSolved(score) ? `Solved in ${exactly(score.seconds)}` : `Won ${score.won} of ${SEEDS.length}`}
        </h2>
        {isOver && <small>{beside}</small>}
      </div>
      {failed ? (
        <p className="empty wrong">{failed}</p>
      ) : (
        <ol>
          {SEEDS.map((seed) => {
            const run = runs.find((it) => it.played.seed === seed);
            return run ? (
              <OneRun key={seed} {...run} game={game} team={fought!.team} contest={contest} />
            ) : (
              <li key={seed} className="is-open">
                <b>{seed}</b>
                <span>{isBusy ? "Fighting" : "Not played"}</span>
              </li>
            );
          })}
        </ol>
      )}
      {isOver && score.won > 0 && fought?.entering && <Enter key={fought.entering.runs.map((it) => it.seconds).join()} entering={fought.entering} score={score} ranking={ranking} />}
    </section>
  );
}

function OneRun({ played: { seed, isCleared, seconds, deaths }, whole, game, team, contest }: Fought["runs"][number] & { game: Game; team: Team; contest: string }) {
  const reasons = isCleared ? [] : findings(game, team, whole).filter((it) => it.is === "bad");
  return (
    <li className={isCleared ? "is-won" : "is-lost"}>
      <b>{seed}</b>
      <span>
        {isCleared ? `Won after ${clock(seconds)}` : "Lost"}
        {isCleared && <small>{deaths === 0 ? "Nobody died" : count(deaths, "death")}</small>}
        {reasons.slice(0, REASONS).map((it) => (
          <small key={it.text}>{it.text}</small>
        ))}
      </span>
      <Watch game={game} team={team} run={whole} contest={contest} />
    </li>
  );
}

function Watch({ game, team, run, contest }: { game: Game; team: Team; run: Run; contest: string }) {
  const [link, setLink] = useState<string>();
  useEffect(() => {
    let isGone = false;
    linkToFilm(game, team, run.seed, run, contest).then((it) => void (isGone || setLink(it)), console.error);
    return () => void (isGone = true);
  }, [team, run]);
  return (
    <a className="button" href={link} title="In the fight cinema. Your computer draws it">
      <Sign of="play" size={13} />
      Watch in 3D
    </a>
  );
}

function Enter({ entering, score, ranking }: { entering: Entering; score: Score; ranking: Rankings }) {
  const [name, setName] = useState(entering.team.name.slice(0, MOST_NAME));
  const [isIn, setIn] = useState(false);
  const { isBusy, wrong, act } = useDoing();
  const { mine } = ranking;
  const before = mine && !mine.isRefused ? scoreOf(mine.runs) : null;
  if (isIn) {
    return (
      <p className="enter good" role="status">
        You take part. In the next minutes our server plays your runs again.
      </p>
    );
  }
  if (before && byScore(before, score) <= 0) return <p className="enter quiet">{`You take part with ${mine!.name || "a team"}, which did at least as well: ${resultOf(before)}.`}</p>;
  if (!me().user) {
    return (
      <p className="enter">
        <a className="button is-main" href="/account">
          Sign in to enter the ranking
        </a>
        <span className="quiet">Your team stays as it is, and you play the five runs once more.</span>
      </p>
    );
  }
  const enter = () =>
    act(async () => {
      await enterContest({ data: { ...entering, team: { ...entering.team, name } } });
      setIn(true);
      await ranking.load();
    });
  return (
    <form
      className="enter"
      onSubmit={(event) => {
        event.preventDefault();
        void enter();
      }}
    >
      <label className="choose">
        <span>Name of the team, which everybody sees</span>
        <input type="text" required maxLength={MOST_NAME} value={name} onChange={(event) => setName(event.currentTarget.value)} />
      </label>
      <button type="submit" className="act" disabled={isBusy || name.trim() === ""}>
        <Sign of="podium" size={16} />
        {before ? "Replace your entry" : "Enter the ranking"}
      </button>
      {wrong && <p className="wrong">{wrong}</p>}
    </form>
  );
}
