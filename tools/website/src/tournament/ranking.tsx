// All teams of a week, the best one first.

import { useState } from "react";
import { me } from "../account/me";
import { useDoing } from "../account/sign-in";
import { forgetThisName } from "../contest/calls";
import type { Ranked } from "../contest/contest";
import { tenths } from "../leaderboard/words";
import { Classes } from "../measured/maps";
import { mean } from "../measured/results";
import { Sign } from "../site/ui";
import { count } from "../site/words";
import { timeOf } from "./tournament";
import { FINALISTS } from "./week";
import { nameOf, resultOf } from "./words";

/** Lines before "Show all". */
const SHOWN = 20;

export function Ranking({ teams, isOpen, again }: { teams: readonly Ranked[]; isOpen: boolean; again: () => void }) {
  const [isAll, showAll] = useState(false);
  const ranked = teams.map((it, at) => ({ it, rank: at + 1 }));
  const shown = ranked.filter(({ it, rank }) => isAll || rank <= SHOWN || it.isMine);
  return (
    <section className="pane" aria-label="Ranking">
      <div className="head">
        <h2>Ranking</h2>
        <small>{teams.length > 0 && `${count(teams.length, "team")}, ${isOpen ? `and the best ${FINALISTS} go to the finals` : `and the best ${FINALISTS} went to the finals`}`}</small>
      </div>
      {teams.length === 0 ? (
        <p className="empty">{isOpen ? "Nobody has entered a team yet. Be the first one." : "Nobody has entered a team."}</p>
      ) : (
        <div className="scrolls-x">
          <table>
            <thead>
              <tr>
                <th />
                <th>Team</th>
                <th className="number">Result</th>
                <th className="number on-pc">Won</th>
                <th className="number on-pc">Deaths</th>
                <th className="on-pc">Checked</th>
              </tr>
            </thead>
            <tbody>
              {shown.map(({ it, rank }) => (
                <Line key={it.id} of={it} rank={rank} isLastIn={rank === FINALISTS && teams.length > FINALISTS} again={again} />
              ))}
            </tbody>
          </table>
        </div>
      )}
      {teams.length > SHOWN && (
        <button type="button" className="plain more" onClick={() => showAll(!isAll)}>
          {isAll ? "Show only the best" : `Show all ${teams.length}`}
        </button>
      )}
    </section>
  );
}

function Line({ of, rank, isLastIn, again }: { of: Ranked; rank: number; isLastIn: boolean; again: () => void }) {
  const { id, name, by, isMine, classes, runs, checked } = of;
  const won = `${runs.filter((it) => it.isCleared).length} of ${runs.length}`;
  const deaths = tenths(mean(runs.map((it) => it.deaths)));
  const isChecked = checked === runs.length;
  const { act, wrong } = useDoing();
  return (
    <tr className={[isMine ? "is-mine" : "", isLastIn ? "is-last-in" : ""].join(" ").trim() || undefined}>
      <td className={rank <= 3 ? `number rank is-${rank}` : "number rank"}>{rank}</td>
      <td className="team">
        <Classes of={classes} />
        <span>
          <b>{nameOf(of)}</b>
          {name && <small> by {isMine ? "you" : by}</small>}
          <small className="on-phone">{`${won} won, ${deaths} deaths`}</small>
          {name && !isMine && me().user?.isAdmin && (
            <button type="button" className="ghost" title="Only admins see this. The team is then called by who has entered it" onClick={() => void act(() => forgetThisName({ data: { id } }).then(again))}>
              Take away the name
            </button>
          )}
          {wrong && <small className="wrong"> {wrong}</small>}
        </span>
      </td>
      <td className="number">
        <b>{resultOf(timeOf(runs))}</b>
      </td>
      <td className="number on-pc">{won}</td>
      <td className="number on-pc">{deaths}</td>
      <td className="on-pc">
        <span className={isChecked ? "good checked" : "quiet checked"} title={`Our server has played ${checked} of its ${runs.length} runs again, and they ended the same`}>
          {checked > 0 && <Sign of="check" size={14} />}
          {checked === 0 ? "Not yet" : `${checked} of ${runs.length}`}
        </span>
      </td>
    </tr>
  );
}
