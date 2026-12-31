// What players say about a team that they have played in the game, beside what the simulation says.

import "./style.css";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { me } from "../account/me";
import { useDoing } from "../account/sign-in";
import { judgeThisComment } from "../admin/calls";
import type { Place } from "../leaderboard/leaderboard";
import { nameOfPlace } from "../leaderboard/words";
import type { MapOf } from "../site/data";
import { Sign } from "../site/ui";
import { amount, count, whyOf } from "../site/words";
import { askComments, askTallies, reportThisComment, sayThis, unsayThis } from "./calls";
import { MOST_WORDS, type About, type CommentRow, type Comments, type Tally } from "./comments";

const day = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", year: "numeric" });

/** "5 of 6", with a bar. */
export const Worked = ({ of }: { of: Tally | undefined }): ReactNode =>
  of && of.all > 0 && (
    <span className="rate-of" title={`It worked in the game for ${of.worked} of ${count(of.all, "player")}`}>
      <span className={of.worked / of.all >= 0.75 ? "bar" : "bar is-fair"} style={{ "--part": `${(100 * of.worked) / of.all}%` }} />
      {`${amount(of.worked)} of ${amount(of.all)}`}
    </span>
  );

export type Tallies = Record<string, Tally>;
/** For the lines of a leaderboard, by team. Without an answer there are just none. `place` stays the same as long as the page is open. */
export function useTallies(place: Place | null): [Tallies, again: () => void] {
  const [tallies, setTallies] = useState<Tallies>({});
  const again = useCallback(() => void askTallies({ data: { at: place } }).then(setTallies, console.error), []);
  useEffect(again, []);
  return [tallies, again];
}

const isSame = (a: Place, b: Place) => a.map === b.map && a.farm === b.farm && a.mode === b.mode;

interface Of {
  about: About;
  /** Where somebody can have played it. */
  places: readonly [Place, ...Place[]];
  maps: readonly MapOf[];
  /** Stands next to what players say. */
  beside?: ReactNode;
  /** Somebody has said something. */
  changed?: () => void;
}

export function CommentsOn({ about, places, maps, beside, changed }: Of) {
  const [said, setSaid] = useState<Comments | null>(null);
  const [failed, setFailed] = useState("");
  const read = () =>
    askComments({ data: about }).then(
      (it) => (setSaid(it), setFailed("")),
      (error: unknown) => setFailed(whyOf(error)),
    );
  useEffect(() => void read(), []);
  const again = async () => {
    await read();
    changed?.();
  };
  const rows = said?.rows ?? [];
  const nameOf = (it: Place) => `${nameOfPlace(it, maps)}, ${it.mode} mode`;
  const list = (some: CommentRow[]) => (
    <ul>
      {some.map((it) => (
        <One key={it.id} of={it} place={places.length > 1 || !isSame(it.at, places[0]) ? nameOf(it.at) : null} again={again} />
      ))}
    </ul>
  );
  const [now, earlier] = [rows.filter((it) => !it.isEarlier), rows.filter((it) => it.isEarlier)];
  return (
    <div className="comments">
      <div className="numbers">
        {beside}
        <div>
          <h2>In the game</h2>
          {said && (said.tally.all > 0 ? <Worked of={said.tally} /> : <span className="quiet">Nobody has said yet how it went.</span>)}
          {said && said.tally.all > 0 && <small>{said.tally.all === 1 ? "player says" : "players say"} that it worked</small>}
        </div>
      </div>
      {failed && <p className="wrong">What players say could not be loaded. {failed}</p>}
      {said && now.length > 0 && list(now)}
      {said && earlier.length > 0 && (
        <>
          <h3>Before the team was changed</h3>
          {list(earlier)}
        </>
      )}
      {said && <Say about={about} places={places} nameOf={nameOf} rows={now} again={again} />}
    </div>
  );
}

function One({ of, place, again }: { of: CommentRow; place: string | null; again: () => Promise<void> }) {
  const { user } = me();
  const { isBusy, wrong, act } = useDoing();
  const [isSure, setSure] = useState(false);
  const [isSent, setSent] = useState(false);
  const about = [...(place ? [place] : []), day.format(of.changedAt), ...(of.isSharer && !of.isMine ? ["has shared this team"] : [])].join(", ");
  const [ask, sure, what] = of.isMine
    ? ["Take it back", "Yes, take it back", () => unsayThis({ data: { id: of.id } }).then(again)]
    : user?.isAdmin
      ? ["Hide", "Yes, hide it from everybody", () => judgeThisComment({ data: { id: of.id, verdict: "hide" } }).then(again)]
      : ["Report", "Yes, tell an admin", () => reportThisComment({ data: { id: of.id } }).then(() => setSent(true))];
  return (
    <li>
      <span className={of.worked ? "good" : "bad"}>
        <Sign of={of.worked ? "check" : "close"} size={18} />
      </span>
      <div>
        <p>
          <b>
            {of.worked ? "Worked for" : "Did not work for"} {of.isMine ? "you" : of.by}
          </b>{" "}
          <small>{about}</small>
        </p>
        {of.words && <p className="their-words">{of.words}</p>}
        {of.isHidden && <p className="fair">This is hidden until an admin has looked at it. Only you still see it.</p>}
        {wrong && <p className="wrong">{wrong}</p>}
      </div>
      {isSent ? (
        <small>An admin will look at it.</small>
      ) : (
        user && (
          <button type="button" className={isSure ? "ghost danger" : "ghost"} disabled={isBusy} onClick={() => (isSure ? void act(what) : setSure(true))}>
            {isSure ? sure : ask}
          </button>
        )
      )}
    </li>
  );
}

function Say({ about, places, nameOf, rows, again }: Pick<Of, "about" | "places"> & { nameOf: (it: Place) => string; rows: readonly CommentRow[]; again: () => Promise<void> }) {
  const { user } = me();
  const [at, setAt] = useState(0);
  const place = places[at] ?? places[0];
  if (!user) {
    return (
      <p className="say">
        Did you play it in the game? <a href="/account">Sign in</a> to say how it went.
      </p>
    );
  }
  const own = rows.find((it) => it.isMine && isSame(it.at, place));
  return (
    <div className="say">
      <h3>{own ? "Change what you have said" : places.length > 1 ? "Did you play it in the game?" : `Did you play it in the game, on ${nameOf(place)}?`}</h3>
      {places.length > 1 && (
        <label className="choose">
          <span>Where</span>
          <select value={at} onChange={(event) => setAt(Number(event.currentTarget.value))}>
            {places.map((it, index) => (
              <option key={index} value={index}>
                {nameOf(it)}
              </option>
            ))}
          </select>
        </label>
      )}
      <Words key={`${at} ${own?.changedAt}`} own={own} send={(worked, words) => sayThis({ data: { about: "team" in about ? { ...about, at: place } : about, worked, words } }).then(again)} />
    </div>
  );
}

function Words({ own, send }: { own: CommentRow | undefined; send: (worked: boolean, words: string) => Promise<void> }) {
  const [worked, setWorked] = useState(own?.worked ?? null);
  const [words, setWords] = useState(own?.words ?? "");
  const { isBusy, wrong, act } = useDoing();
  const isNew = worked !== null && (worked !== own?.worked || words !== own.words);
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (worked !== null) void act(() => send(worked, words));
      }}
    >
      <div className="toggles" role="group" aria-label="How it went">
        <button type="button" aria-pressed={worked === true} onClick={() => setWorked(true)}>
          <Sign of="check" size={14} />
          It worked
        </button>
        <button type="button" aria-pressed={worked === false} onClick={() => setWorked(false)}>
          <Sign of="close" size={14} />
          It did not work
        </button>
      </div>
      {worked !== null && (
        <>
          <label className="choose">
            <span>What should others know? You can leave this empty. With words, your name stands next to them.</span>
            <textarea rows={3} maxLength={MOST_WORDS} value={words} onChange={(event) => setWords(event.currentTarget.value)} />
          </label>
          <button type="submit" className="button is-main" disabled={isBusy || !isNew}>
            {own ? "Save the change" : "Say it"}
          </button>
        </>
      )}
      {wrong && (
        <p className="wrong" role="alert">
          {wrong}
        </p>
      )}
    </form>
  );
}
