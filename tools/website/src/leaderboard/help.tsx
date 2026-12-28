import { useState } from "react";
import type { Game } from "../build-editor/numbers";
import type { MapOf } from "../site/data";
import { nameOfMap } from "../site/now";
import { Sign } from "../site/ui";
import { amount, count } from "../site/words";
import { useHelping } from "./helping";
import type { Place } from "./leaderboard";
import { isSending, setSending } from "./send";

/** The button that lets this browser play for others. */
export function Help({ game, maps, at }: { game: Game | null; maps: readonly MapOf[]; at: Pick<Place, "map" | "mode"> | null }) {
  const { total, now, failed, start, stop } = useHelping(game, at);
  const map = now?.place && maps.find((it) => it.id === now.place!.map);
  return (
    <section className="pane help" aria-label="Help simulate">
      <div className="head">
        <h2>Help simulate</h2>
        {total > 0 && <small className="last">{count(total, "run")} from you</small>}
      </div>
      <p className="about">
        {at ? "Your browser plays teams on this map that nobody has tried often enough." : "Your browser plays teams where too little is known, one map after the other."} The more it plays, the better these lists and the
        team finder get. Stop whenever you like.
      </p>
      {now && (
        <div className="progress" role="status">
          {map ? `${nameOfMap(map)}, ${now.place!.mode}: ${amount(now.done)} of ${amount(now.of)} runs` : "Asking what to play"}
          <span className="bar" style={{ "--part": `${now.of === 0 ? 0 : (now.done / now.of) * 100}%` }} />
        </div>
      )}
      {failed && <p className="about wrong">{failed}</p>}
      <div className="card-buttons">
        {now ? (
          <button type="button" className="button" onClick={stop}>
            Stop
          </button>
        ) : (
          <button type="button" className="button is-main" disabled={!game} onClick={start}>
            <Sign of="play" size={14} />
            {at ? "Help on this map" : "Help simulate"}
          </button>
        )}
      </div>
      <Sending isHelping={now !== null} />
    </section>
  );
}

/** Whether the runs that one plays for oneself are sent as well. */
export function Sending({ isHelping = false }: { isHelping?: boolean }) {
  const [is, set] = useState(isSending);
  return (
    <label className="check sending">
      <input
        type="checkbox"
        checked={is || isHelping}
        disabled={isHelping}
        onChange={(event) => {
          setSending(event.currentTarget.checked);
          set(event.currentTarget.checked);
        }}
      />
      <span>
        Also send what I simulate for myself <small>Without your name and the name of the team</small>
      </span>
    </label>
  );
}
