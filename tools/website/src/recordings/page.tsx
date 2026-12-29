// Where people send in recordings of the game: /recordings. Nobody but them and the admins sees one.

import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { useEffect, useMemo, useRef, useState } from "react";
import { me } from "../account/me";
import { useDoing } from "../account/sign-in";
import { bytes } from "../admin/admin";
import { dayOf } from "../shared/list";
import { Bar, useMaps } from "../site/bar";
import type { MapOf } from "../site/data";
import { LoadingPart } from "../site/loading";
import { nameOfMap } from "../site/now";
import { Sign } from "../site/ui";
import { clock, count } from "../site/words";
import { askRecordings, dropThisRecording } from "./calls";
import { fileOf, type OwnRecording, type Visit } from "./recordings";
import { sendFile, type Doing } from "./send";

export function RecordingsPage() {
  const { user } = me();
  const maps = useMaps();
  const [own, setOwn] = useState<OwnRecording[] | null>(null);
  const [failed, setFailed] = useState("");
  const read = () => askRecordings().then(setOwn, (error: unknown) => setFailed(error instanceof Error ? error.message : String(error)));
  useEffect(() => void (user && read()), []);
  return (
    <>
      <Bar />
      <main className="recordings">
        <div className="main">
          <section className="pane">
            <div className="head">
              <h1>Send in recordings</h1>
            </div>
            <div className="about">
              <p>The simulation only knows maps that somebody has recorded in the game. Yours can add one that is missing, or make one better that is there.</p>
              <ol>
                <li>Open "Recordings" in the Rust4GW program on your PC, choose your character, and press "Record".</li>
                <li>Play the map as you always do, best in hard mode, and visit as much of it as you can. Then press "Stop recording".</li>
                <li>Send the file here. It lies in the folder "logs/recordings" of the program.</li>
              </ol>
            </div>
            {user ? (
              <Send sent={(it) => setOwn((all) => [it, ...(all ?? [])])} />
            ) : (
              <div className="card-buttons">
                <a className="button is-main" href="/account">
                  Sign in to send one
                </a>
              </div>
            )}
          </section>
          {user && (
            <section className="pane">
              <div className="head">
                <h2>Your recordings</h2>
              </div>
              {own && own.length > 0 ? <Own rows={own} maps={maps ?? []} again={read} /> : own || failed ? <p className={failed ? "empty wrong" : "empty"}>{failed || "You haven't sent any yet."}</p> : <LoadingPart what="Loading your recordings" />}
            </section>
          )}
        </div>
        <aside>
          <section className="pane">
            <div className="head">
              <h2>Who can see them</h2>
            </div>
            <div className="about">
              <p>Only you and the admins of this website. What a recording tells about maps and foes goes into our database, without anything about you.</p>
              <p>In the file is what happened in the game, when you played, and the skills, gear and titles of your character and your heroes. The name of your character is not in it.</p>
              <p>You can delete it here whenever you want.</p>
            </div>
          </section>
          {maps && <Missing maps={maps} />}
        </aside>
      </main>
    </>
  );
}

interface Sending {
  name: string;
  now: Doing | "waiting" | "sent" | { wrong: string };
}
const SAID: Record<Exclude<Sending["now"], object>, string> = { waiting: "waits", packing: "is being packed", sending: "is on its way", sent: "is here, thank you" };

function Send({ sent }: { sent: (one: OwnRecording) => void }) {
  const file = useRef<HTMLInputElement>(null);
  const [all, setAll] = useState<Sending[]>([]);
  const [isBusy, setBusy] = useState(false);
  const [isOver, setOver] = useState(false);
  const send = async (files: File[]) => {
    if (files.length === 0 || isBusy) return;
    setBusy(true);
    setAll(files.map(({ name }) => ({ name, now: "waiting" })));
    // One after the other, so that a slow line gets each of them through
    for (const [at, one] of files.entries()) {
      const tell = (now: Sending["now"]) => setAll((it) => it.map((other, index) => (index === at ? { ...other, now } : other)));
      try {
        sent(await sendFile(one, tell));
        tell("sent");
      } catch (error) {
        tell({ wrong: error instanceof Error ? error.message : String(error) });
      }
    }
    setBusy(false);
  };
  return (
    <div
      className={isOver ? "send is-over" : "send"}
      onDragOver={(event) => {
        event.preventDefault();
        setOver(true);
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(event) => {
        event.preventDefault();
        setOver(false);
        void send([...event.dataTransfer.files]);
      }}
    >
      <input
        ref={file}
        type="file"
        accept=".jsonl"
        multiple
        hidden
        onChange={(event) => {
          void send([...(event.currentTarget.files ?? [])]);
          event.currentTarget.value = "";
        }}
      />
      <button type="button" className="act" disabled={isBusy} onClick={() => file.current?.click()}>
        Choose files
      </button>
      <span className="quiet on-pc">or drop them here</span>
      {all.length > 0 && (
        <ul role="status">
          {all.map(({ name, now }, at) => (
            <li key={at}>
              <b>{name}</b> <span className={typeof now === "object" ? "wrong" : now === "sent" ? "good" : "quiet"}>{typeof now === "object" ? now.wrong : SAID[now]}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

/** What was played, such as "Wajjun Bazaar, hard mode, 32:10, 180 of 212 foes". */
export function Visits({ of, maps }: { of: readonly Visit[]; maps: readonly MapOf[] }) {
  return (
    <ul className="visits">
      {of.map((it, at) => {
        const map = maps.find((other) => other.id === it.map);
        return (
          <li key={at}>
            <b>{map ? nameOfMap(map) : `Map ${it.map}`}</b>
            <small>
              {it.isHard ? "hard" : "normal"} mode, {clock(it.seconds)}, {it.isCleared ? `all ${count(it.killed, "foe")}` : `${it.killed} of ${count(it.foes, "foe")}`}
            </small>
          </li>
        );
      })}
    </ul>
  );
}

function Own({ rows, maps, again }: { rows: OwnRecording[]; maps: readonly MapOf[]; again: () => Promise<void> }) {
  const { isBusy, wrong, act } = useDoing();
  const [sure, setSure] = useState<string | null>(null);
  return (
    <>
      {wrong && <p className="empty wrong">{wrong}</p>}
      <table>
        <thead>
          <tr>
            <th>Played</th>
            <th className="on-pc number">On</th>
            <th className="on-pc number">Size</th>
            <th>State</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {rows.map((it) => (
            <tr key={it.id}>
              <td>
                <Visits of={it.visits} maps={maps} />
              </td>
              <td className="on-pc number">{dayOf(it.playedAt)}</td>
              <td className="on-pc number">{bytes(it.size)}</td>
              <td className={it.isUsed ? "good" : "quiet"}>{it.isUsed ? "used" : "waits"}</td>
              <td className="buttons">
                <a className="button" href={fileOf(it.id)} download aria-label={`Download ${it.name}`} title="Download">
                  <Sign of="save" size={15} />
                </a>
                {sure === it.id ? (
                  <button type="button" className="danger" disabled={isBusy} onClick={() => void act(async () => (await dropThisRecording({ data: { id: it.id } }), await again()))}>
                    Yes, delete it
                  </button>
                ) : (
                  <button type="button" onClick={() => setSure(it.id)}>
                    Delete
                  </button>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="quiet hint">"Used" means that an admin has added what it tells to our database. Then you can delete the file, and we keep what it told.</p>
    </>
  );
}

/** Nobody can be there in hard mode. */
const EASY = "Ascalon (pre-Searing)";

function Missing({ maps }: { maps: readonly MapOf[] }) {
  const byCampaign = useMemo(() => {
    const missing = maps.filter((it) => it.what === "area" && it.foes.hard === 0 && it.campaign !== null && it.region !== EASY);
    const all = new Map<string, MapOf[]>();
    for (const it of missing) all.set(it.campaign!, [...(all.get(it.campaign!) ?? []), it]);
    return [...all].map(([name, maps]) => ({ name, maps: maps.sort((a, b) => a.name.localeCompare(b.name)) }));
  }, [maps]);
  if (byCampaign.length === 0) return null;
  return (
    <section className="pane missing">
      <div className="head">
        <h2>Not recorded in hard mode yet</h2>
      </div>
      {byCampaign.map(({ name, maps }) => (
        <details key={name}>
          <summary>
            {name} <span className="quiet">{count(maps.length, "area")}</span>
          </summary>
          <ul>
            {maps.map((it) => (
              <li key={it.id}>{it.name}</li>
            ))}
          </ul>
        </details>
      ))}
    </section>
  );
}
