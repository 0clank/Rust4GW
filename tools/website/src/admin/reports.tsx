// What people have reported, and what is hidden: /admin/reports

import { useDoing } from "../account/sign-in";
import { dayOf } from "../shared/list";
import type { ReportedRow, Verdict } from "./admin";
import { askReported, judgeThis, judgeThisCollection } from "./calls";
import { useAnswer } from "./page";

export function ReportsPart() {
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

const KINDS: Record<ReportedRow["kind"], string> = { team: "team", way: "farm route", collection: "collection" };
const JUDGE = { team: judgeThis, way: judgeThis, collection: judgeThisCollection };

function Reported({ of, again }: { of: ReportedRow; again: () => Promise<void> }) {
  const { isBusy, wrong, act } = useDoing();
  const button = (name: string, verdict: Verdict) => (
    <button type="button" disabled={isBusy} onClick={() => void act(async () => (await JUDGE[of.kind]({ data: { id: of.id, verdict } }), await again()))}>
      {name}
    </button>
  );
  return (
    <article>
      <h3>
        <a href={`/${of.kind === "collection" ? "collections" : "teams"}/${of.id}`}>{of.name}</a> <span className="quiet">{KINDS[of.kind]} by {of.by}{of.isHidden && of.reports.length > 0 && ", hidden"}</span>
      </h3>
      <ul>
        {of.reports.map((it, at) => (
          <li key={at}>
            <q>{it.why}</q> <small className="quiet">{it.by}, {dayOf(it.at)}</small>
          </li>
        ))}
      </ul>
      <div className="actions">
        {of.isHidden ? button("Show it again", "show") : button("Hide it from everybody", "hide")}
        {of.reports.length > 0 && button(of.isHidden ? "Leave it hidden" : "Nothing is wrong with it", "keep")}
      </div>
      {wrong && <p className="wrong">{wrong}</p>}
    </article>
  );
}
