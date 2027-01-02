// What people have reported, and what is hidden: /admin/reports

import { useDoing } from "../account/sign-in";
import { REPORTS_TO_HIDE, type ReportedComment } from "../comments/comments";
import { dayOf } from "../shared/list";
import { KINDS } from "../shared/shared";
import { linkTo } from "../site/now";
import { count } from "../site/words";
import type { ReportedRow, Verdict } from "./admin";
import { askReported, askReportedComments, judgeThis, judgeThisCollection, judgeThisComment } from "./calls";
import { useAnswer } from "./page";

export const ReportsPart = () => (
  <>
    <SharedPart />
    <CommentsPart />
  </>
);

function SharedPart() {
  const { answer: rows, failed, again } = useAnswer(askReported);
  const [open, hidden] = [rows?.filter((it) => it.reports.length > 0) ?? [], rows?.filter((it) => it.reports.length === 0) ?? []];
  return (
    <>
      {failed && <p className="wrong">{failed}</p>}
      <section className="pane reports">
        <div className="head">
          <h2>Reported</h2>
        </div>
        {open.map((it) => (
          <Reported key={it.id} of={it} again={again} />
        ))}
        {rows && open.length === 0 && <p className="empty">Nobody has reported anything.</p>}
      </section>
      {hidden.length > 0 && (
        <section className="pane reports">
          <div className="head">
            <h2>Hidden</h2>
          </div>
          {hidden.map((it) => (
            <Reported key={it.id} of={it} again={again} />
          ))}
        </section>
      )}
    </>
  );
}

/** What players say about teams. */
function CommentsPart() {
  const { answer: rows, failed, again } = useAnswer(askReportedComments);
  const list = (title: string, some: readonly ReportedComment[]) => (
    <section className="pane reports">
      <div className="head">
        <h2>{title}</h2>
      </div>
      {some.map((it) => (
        <article key={it.id}>
          <h3>
            {it.worked ? "Worked" : "Did not work"} for {it.by} <span className="quiet">{dayOf(it.changedAt)}, {it.shared ? <>about <a href={`/teams/${it.shared.id}`}>{it.shared.name}</a></> : "on a leaderboard"}{it.isHidden && it.reports > 0 && ", hidden"}</span>
          </h3>
          {it.words && <p className="their-words">{it.words}</p>}
          {it.reports > 0 && <p className="quiet">{count(it.reports, "player has", "players have")} reported it.{it.reports >= REPORTS_TO_HIDE && !it.isHidden && " Nobody sees it until you decide."}</p>}
          <Decide isHidden={it.isHidden} isReported={it.reports > 0} judge={(verdict) => judgeThisComment({ data: { id: it.id, verdict } }).then(again)} />
        </article>
      ))}
      {some.length === 0 && <p className="empty">Nobody has reported a comment.</p>}
    </section>
  );
  const hidden = rows?.filter((it) => it.reports === 0) ?? [];
  return (
    <>
      {failed && <p className="wrong">{failed}</p>}
      {rows && list("Reported comments", rows.filter((it) => it.reports > 0))}
      {hidden.length > 0 && list("Hidden comments", hidden)}
    </>
  );
}

function Decide({ isHidden, isReported, judge }: { isHidden: boolean; isReported: boolean; judge: (verdict: Verdict) => Promise<void> }) {
  const { isBusy, wrong, act } = useDoing();
  const button = (name: string, verdict: Verdict) => (
    <button type="button" disabled={isBusy} onClick={() => void act(() => judge(verdict))}>
      {name}
    </button>
  );
  return (
    <>
      <div className="actions">
        {isHidden ? button("Show it again", "show") : button("Hide it from everybody", "hide")}
        {isReported && button(isHidden ? "Leave it hidden" : "Nothing is wrong with it", "keep")}
      </div>
      {wrong && <p className="wrong">{wrong}</p>}
    </>
  );
}

const linkOf = ({ kind, id }: ReportedRow) => (kind === "collection" ? linkTo("collections", id) : linkTo(KINDS[kind].page, id));

function Reported({ of, again }: { of: ReportedRow; again: () => Promise<void> }) {
  return (
    <article>
      <h3>
        <a href={linkOf(of)}>{of.name}</a> <span className="quiet">{of.kind === "collection" ? "collection" : KINDS[of.kind].one} by {of.by}{of.isHidden && of.reports.length > 0 && ", hidden"}</span>
      </h3>
      <ul>
        {of.reports.map((it, at) => (
          <li key={at}>
            <q>{it.why}</q> <small className="quiet">{it.by}, {dayOf(it.at)}</small>
          </li>
        ))}
      </ul>
      <Decide isHidden={of.isHidden} isReported={of.reports.length > 0} judge={(verdict) => (of.kind === "collection" ? judgeThisCollection : judgeThis)({ data: { id: of.id, verdict } }).then(again)} />
    </article>
  );
}
