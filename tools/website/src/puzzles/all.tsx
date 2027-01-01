// All puzzle fights side by side.

import { useState } from "react";
import { wordsOf } from "../contest/rules";
import { linkTo } from "../site/now";
import { Portrait, Sign } from "../site/ui";
import { capital, count } from "../site/words";
import { ownBests } from "./own";
import { puzzleAt, type Puzzle } from "./puzzles";
import { byScore, isSolved, scoreOf, type Score } from "./season";
import type { PuzzleLine, PuzzlesPage } from "./shown";
import { solvedIn } from "./solved";
import { daysLeft, Hard, nameOfMonth, resultOf } from "./words";

export function AllPuzzles({ of: { month, puzzles } }: { of: PuzzlesPage }) {
  const [now] = useState(Date.now);
  const [here] = useState(() => ownBests(month));
  const all = puzzles.flatMap((line) => {
    const puzzle = puzzleAt(line.slug);
    if (!puzzle) return [];
    // What this browser remembers can be better than what was entered, and the other way round on another device
    const results = [here[line.slug], line.mine && scoreOf(line.mine.runs)].filter((it) => it != null).sort(byScore);
    return [{ puzzle, line, own: results[0] }];
  });
  const solved = all.filter(({ own }) => own && isSolved(own)).length;
  return (
    <main className="puzzles">
      <header>
        <div>
          <h1>Puzzle fights</h1>
          <p>One boss and one odd rule. Find a team that wins anyway, and then a faster one.</p>
          <p>{`The ranking of ${nameOfMonth(month)} is open for ${daysLeft(month, now)}. Then a new one begins.`}</p>
        </div>
        <p className="solved-of">
          <b>{solved}</b> of {all.length} solved
        </p>
      </header>
      <ul className="all-puzzles">
        {all.map((it) => (
          <Card key={it.puzzle.slug} {...it} />
        ))}
      </ul>
    </main>
  );
}

function Card({ puzzle, line: { boss, teams, first, mine }, own }: { puzzle: Puzzle; line: PuzzleLine; own: Score | undefined }) {
  const ours = solvedIn(puzzle.slug);
  const isSolvedHere = own !== undefined && isSolved(own);
  return (
    <li className="pane">
      <a href={linkTo("puzzles", puzzle.slug)}>
        <span className="who">
          <Portrait file={boss.picture} sign="skull" of={boss.profession} />
          <span>
            <b>{puzzle.name}</b>
            <small>{puzzle.boss}</small>
            <Hard of={puzzle.hard} />
          </span>
          {isSolvedHere && (
            <span className="is-solved" title="You have solved it">
              <Sign of="check" size={20} />
            </span>
          )}
        </span>
        <span className="odd">
          {puzzle.rules
            .filter((it) => it.is !== "no_consumables")
            .map((it) => (
              <span key={wordsOf(it)}>{it.is === "without" ? `No ${capital(it.profession)}` : wordsOf(it)}</span>
            ))}
        </span>
        <span className="times">
          <span>
            <small>{first ? `1. ${first.by}` : "Our team"}</small>
            {first ? resultOf(scoreOf(first.runs)) : ours ? resultOf({ won: 5, ...ours }) : "not solved"}
          </span>
          <span className={isSolvedHere ? "good" : undefined}>
            <small>{mine ? `You, ${mine.rank} of ${teams}` : "You"}</small>
            {own ? resultOf(own) : "not tried"}
          </span>
        </span>
        {teams > 0 && !mine && <span className="unseen">{count(teams, "team")} in the ranking</span>}
      </a>
    </li>
  );
}
