// "Share" in the build editor and in the route planner: shows a team, a way or a build to everybody.

import "./publish.css";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { me } from "../account/me";
import { linkTo } from "../site/now";
import { shareThis } from "./calls";
import { KINDS, MOST_NAME, MOST_NOTE, type SHARED_KINDS } from "./shared";

interface Of {
  kind: (typeof SHARED_KINDS)[number];
  name: string;
  /** It has no name of its own, so somebody can choose one here. */
  isUnnamed?: boolean;
  content: (name: string) => object;
  /** What else one can say about it. */
  more?: ReactNode;
  close: () => void;
}

export function Publish({ kind, name: first, isUnnamed = false, content, more, close }: Of) {
  const box = useRef<HTMLDialogElement>(null);
  useEffect(() => box.current?.showModal(), []);
  const [name, setName] = useState(first);
  const [note, setNote] = useState("");
  const [isBusy, setBusy] = useState(false);
  const [wrong, setWrong] = useState("");
  const { user } = me();
  const send = async () => {
    setBusy(true);
    setWrong("");
    try {
      const id = await shareThis({ data: { kind, content: content(name), note } });
      location.assign(linkTo(KINDS[kind].page, id));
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
        <h2>{isUnnamed ? `Share this ${KINDS[kind].one}` : `Share "${name}"`}</h2>
        {user ? (
          <>
            <p>{`Everybody can see this ${KINDS[kind].one} on this website, with your name (${user.name}), rate it and take a copy. You can take it back at any time.`}</p>
            {isUnnamed && (
              <label className="choose">
                <span>Its name</span>
                <input required maxLength={MOST_NAME} value={name} onChange={(event) => setName(event.currentTarget.value)} />
              </label>
            )}
            {more}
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
