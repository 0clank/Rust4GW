// A window for a new collection.

import "../shared/publish.css";
import { useEffect, useRef, useState, type FormEvent, type ReactNode } from "react";
import { me } from "../account/me";
import { useDoing } from "../account/sign-in";
import { linkTo } from "../site/now";
import { makeThis } from "./calls";
import { MOST_COLLECTION_NAME, MOST_COLLECTION_NOTE } from "./collections";

/** A window over the page. A click beside it closes it. */
export function Window({ name, close, submit, children }: { name: string; close: () => void; submit: (event: FormEvent<HTMLFormElement>) => void; children: ReactNode }) {
  const box = useRef<HTMLDialogElement>(null);
  useEffect(() => box.current?.showModal(), []);
  return (
    <dialog ref={box} className="publish" aria-label={name} onClose={close} onClick={(event) => event.target === event.currentTarget && close()}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          submit(event);
        }}
      >
        <h2>{name}</h2>
        {children}
      </form>
    </dialog>
  );
}

export function MakeOne({ close }: { close: () => void }) {
  const [name, setName] = useState("");
  const [note, setNote] = useState("");
  const { isBusy, wrong, act } = useDoing();
  const { user } = me();
  return (
    <Window name="Make a collection" close={close} submit={() => void act(async () => location.assign(linkTo("collections", await makeThis({ data: { name, note } }))))}>
      {user ? (
        <>
          <p>{`Everybody can see it on this website, with your name (${user.name}), as soon as it has a team.`}</p>
          <label className="choose">
            <span>Name</span>
            <input type="text" required maxLength={MOST_COLLECTION_NAME} placeholder="Cheap teams for beginners" value={name} onChange={(event) => setName(event.currentTarget.value)} />
          </label>
          <label className="choose">
            <span>What it is for, if you like</span>
            <textarea rows={3} maxLength={MOST_COLLECTION_NOTE} value={note} onChange={(event) => setNote(event.currentTarget.value)} />
          </label>
        </>
      ) : (
        <p>You need an account to make a collection, so that you can change it later.</p>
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
            Make it
          </button>
        ) : (
          <a className="button is-main" href="/account">
            Sign in
          </a>
        )}
      </div>
    </Window>
  );
}
