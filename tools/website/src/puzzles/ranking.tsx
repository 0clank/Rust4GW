// Who has beaten the boss fastest this month.

import { useEffect, useState } from "react";
import { useDoing } from "../account/sign-in";
import { withdrawFrom } from "../contest/calls";
import type { Ranked } from "../contest/contest";
import { Classes } from "../measured/maps";
import { tenths } from "../leaderboard/words";
import { Sign } from "../site/ui";
import { askPuzzle } from "./calls";
import { idOf, isSolved, scoreOf } from "./season";
import type { OwnEntry, PuzzlePage } from "./shown";
import { nameOfMonth, resultOf } from "./words";

/** Lines before "Show all". */
const SHOWN = 20;
/** Milliseconds. As long as the server plays one's own runs again, the page looks how far it is. */
const LOOK_AGAIN = 10_000;

export interface Rankings {
  teams: Ranked[];
  mine: OwnEntry | null;
  load: () => Promise<void>;
}

const isWaiting = (mine: OwnEntry | null) => mine !== null && !mine.isRefused && mine.checked < mine.runs.length;

export function useRanking(page: PuzzlePage): Rankings {
  const [now, setNow] = useState(page);
  const load = async () => {
    const next = await askPuzzle({ data: { slug: page.shown.slug } });
    if (next) setNow(next);
  };
  const waits = isWaiting(now.mine);
  useEffect(() => {
    if (!waits) return;
    const timer = setInterval(() => void (document.hidden || load().catch(console.error)), LOOK_AGAIN);
    return () => clearInterval(timer);
  }, [waits]);
  return { teams: now.teams, mine: now.mine, load };
}

export function Ranking({ of: { teams, mine, load }, page: { month, shown, before } }: { of: Rankings; page: PuzzlePage }) {
  const [isAll, showAll] = useState(false);
  const { isBusy, wrong, act } = useDoing();
  const takeBack = () => act(async () => (await withdrawFrom({ data: { contest: idOf(shown, month) } }), await load()));
  return (
    <section className="pane ranking" aria-label="Ranking">
      <div className="head">
        <h2>{`Ranking of ${nameOfMonth(month)}`}</h2>
      </div>
      {mine?.isRefused && <p className="enter wrong">Our server has played your runs again, and one of them ended differently. So your team does not count. You can enter again.</p>}
      {teams.length === 0 ? (
        <p className="empty">Nobody has beaten it yet. Win at least one of the five runs, and the first place is yours.</p>
      ) : (
        <Teams of={isAll ? teams : teams.slice(0, SHOWN)} />
      )}
      {teams.length > SHOWN && (
        <button type="button" className="plain more" onClick={() => showAll(!isAll)}>
          {isAll ? "Show only the best" : `Show all ${teams.length}`}
        </button>
      )}
      {mine && (
        <p className="enter">
          <button type="button" disabled={isBusy} onClick={() => void takeBack()}>
            Take your team back
          </button>
          {wrong && <span className="wrong">{wrong}</span>}
        </p>
      )}
      {before.teams.length > 0 && (
        <>
          <h3>{`The best of ${nameOfMonth(before.month)}`}</h3>
          <Teams of={before.teams} />
        </>
      )}
    </section>
  );
}

const Teams = ({ of }: { of: readonly Ranked[] }) => (
  <ol>
    {of.map(({ id, name, by, isMine, classes, runs, checked }, at) => {
      const score = scoreOf(runs);
      return (
        <li key={id} className={isMine ? "is-mine" : undefined}>
          <i>{at + 1}</i>
          <Classes of={classes} />
          <span>
            <b>{name || `Team of ${by}`}</b>
            <small>{isMine ? "You" : by}</small>
          </span>
          <span className="time">
            <b className={isSolved(score) ? undefined : "quiet"}>{resultOf(score)}</b>
            <small>{`${tenths(score.deaths)} deaths`}</small>
          </span>
          <span className={checked === runs.length ? "good" : "quiet"} title={checked === runs.length ? "Our server has played all runs again" : `Our server has played ${checked} of ${runs.length} runs again so far`}>
            <Sign of={checked === runs.length ? "check" : "clock"} size={16} />
          </span>
        </li>
      );
    })}
  </ol>
);
