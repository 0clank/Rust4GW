// What people have recorded and sent in: /admin/recordings

import { useState } from "react";
import { useDoing } from "../account/sign-in";
import { askAllRecordings, dropThisRecording, markThisRecording } from "../recordings/calls";
import { Visits } from "../recordings/page";
import { fileOf, type SentRecording } from "../recordings/recordings";
import { dayOf } from "../shared/list";
import { useMaps } from "../site/bar";
import type { MapOf } from "../site/data";
import { bytes } from "./admin";
import { useAnswer } from "./page";

export function RecordingsPart() {
  const maps = useMaps();
  const { answer: rows, failed, again } = useAnswer(askAllRecordings);
  return (
    <>
      {failed && <p className="wrong">{failed}</p>}
      <section className="pane sent-recordings">
        <div className="head">
          <h2>Recordings</h2>
        </div>
        {(rows ?? []).map((it) => (
          <Sent key={it.id} of={it} maps={maps ?? []} again={again} />
        ))}
        {rows?.length === 0 && <p className="empty">Nobody has sent one yet.</p>}
      </section>
      <p className="quiet admin-hint">
        Download a new one into the folder "logs/recordings" on your PC, and ask Claude there to update the world. Once that is done, press "Mark as used". They are not in the daily backup of the database.
      </p>
    </>
  );
}

function Sent({ of, maps, again }: { of: SentRecording; maps: readonly MapOf[]; again: () => Promise<void> }) {
  const { isBusy, wrong, act } = useDoing();
  const [isSure, setSure] = useState(false);
  return (
    <article>
      <Visits of={of.visits} maps={maps} />
      <p className="quiet">
        By {of.by}, played on {dayOf(of.playedAt)}, sent on {dayOf(of.sentAt)}, {bytes(of.size)} packed
      </p>
      <div className="actions">
        <a className="button" href={fileOf(of.id)} download>
          Download
        </a>
        <button type="button" disabled={isBusy} onClick={() => void act(async () => (await markThisRecording({ data: { id: of.id, isUsed: !of.isUsed } }), await again()))}>
          {of.isUsed ? "Mark as not used" : "Mark as used"}
        </button>
        {isSure ? (
          <button type="button" className="danger" disabled={isBusy} onClick={() => void act(async () => (await dropThisRecording({ data: { id: of.id } }), await again()))}>
            Yes, delete it for {of.by} too
          </button>
        ) : (
          <button type="button" onClick={() => setSure(true)}>
            Delete
          </button>
        )}
        {of.isUsed && <span className="good">Used</span>}
      </div>
      {wrong && <p className="wrong">{wrong}</p>}
    </article>
  );
}
