// "Share" in the build editor and in the route planner: shows a team or a way to everybody.

import "./publish.css";
import { useEffect, useRef, useState } from "react";
import { me } from "../account/me";
import { linkTo } from "../site/now";
import { shareThis } from "./calls";
import { MOST_NOTE, type SharedKind } from "./shared";

export function Publish({ kind, name, content, close }: { kind: SharedKind; name: string; content: () => object; close: () => void }) {
  const box = useRef<HTMLDialogElement>(null);
  useEffect(() => box.current?.showModal(), []);
  const [note, setNote] = useState("");
  const [isBusy, setBusy] = useState(false);
  const [wrong, setWrong] = useState("");
  const { user } = me();
  const send = async () => {
    setBusy(true);
    setWrong("");
    try {
      const id = await shareThis({ data: { kind, content: content(), note } });
      location.assign(linkTo(kind === "way" ? "routes" : "shared", id));
    } catch (error) {
      setWrong(error instanceof Error ? error.message : String(error));
      setBusy(false);
    }
  };
  return (
    <dialog ref={box} className="publish" aria-label="Share" onClose={close} onClick={(event) => event.target === event.currentTarget && close()}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void send();
        }}
      >
        <h2>Share "{name}"</h2>
        {user ? (
          <>
            <p>{`Everybody can see this ${kind} on this website, with your name (${user.name}), rate it and take a copy. You can take it back at any time.`}</p>
            <label className="choose">
              <span>What others should know, if you like</span>
              <textarea rows={5} maxLength={MOST_NOTE} value={note} onChange={(event) => setNote(event.currentTarget.value)} />
            </label>
            <p className="quiet">{`If you have shared one with this name before, this takes its place and keeps the stars.`}</p>
          </>
        ) : (
          <p>To share it with everybody, you need an account, so that you can change it later or take it back. "Copy link" works without one.</p>
        )}
        {wrong && (
          <p className="wrong" role="alert">
            {wrong}
          </p>
        )}
        <div className="publish-buttons">
          <button type="button" onClick={close}>
            Cancel
          </button>
          {user ? (
            <button type="submit" className="act" disabled={isBusy}>
              Share it
            </button>
          ) : (
            <a className="button is-main" href="/account">
              Sign in
            </a>
          )}
        </div>
      </form>
    </dialog>
  );
}
