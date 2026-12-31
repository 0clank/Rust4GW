// "Add to a collection" at a shared team and at a team of a leaderboard.

import "./add.css";
import { useEffect, useState } from "react";
import { me } from "../account/me";
import { useDoing } from "../account/sign-in";
import { LoadingPart } from "../site/loading";
import { linkTo } from "../site/now";
import { Icon } from "../site/ui";
import { count } from "../site/words";
import { addThis, askCollectionsWith, askOwn, makeThis, removeThis } from "./calls";
import { MOST_COLLECTION_NAME, type OwnCollection, type Source } from "./collections";
import { Window } from "./make";

export function AddTo({ team, name }: { team: Source; name: string }) {
  const [isOpen, setOpen] = useState(false);
  return (
    <>
      <button type="button" className="button" onClick={() => setOpen(true)}>
        Add to a collection
      </button>
      {isOpen && <Choose team={team} name={name} close={() => setOpen(false)} />}
    </>
  );
}

function Choose({ team, name, close }: { team: Source; name: string; close: () => void }) {
  const [own, setOwn] = useState<OwnCollection[] | null>(null);
  const [wanted, setWanted] = useState("");
  const { isBusy, wrong, act } = useDoing();
  const { user } = me();
  const read = async () => setOwn(await askOwn({ data: team }));
  useEffect(() => void (user && act(read)), []);
  const change = ({ id, has }: OwnCollection) => act(async () => (await (has ? removeThis({ data: { id, team: has } }) : addThis({ data: { id, team } })), await read()));
  const make = () =>
    act(async () => {
      const id = await makeThis({ data: { name: wanted, note: "" } });
      setWanted("");
      try {
        await addThis({ data: { id, team } });
      } finally {
        await read();
      }
    });
  return (
    <Window name={`Add "${name}" to a collection`} close={close} submit={() => void make()}>
      {!user ? (
        <p>With an account you can put teams together in one list, and share it with everybody.</p>
      ) : !own ? (
        !wrong && <LoadingPart what="Loading your collections" />
      ) : (
        <>
          {own.length > 0 && (
            <ul className="own-collections">
              {own.map((it) => (
                <li key={it.id}>
                  <button type="button" aria-pressed={it.has !== null} disabled={isBusy} onClick={() => void change(it)}>
                    <span className="box">{it.has !== null && <Icon of="check" />}</span>
                    <span>{it.name}</span>
                    <small>{count(it.teams, "team")}</small>
                  </button>
                  <a href={linkTo("collections", it.id)}>Open</a>
                </li>
              ))}
            </ul>
          )}
          <div className="new-one">
            <input type="text" aria-label="Name of a new collection" placeholder={own.length > 0 ? "Or a new collection" : "Name of your first collection"} required maxLength={MOST_COLLECTION_NAME} value={wanted} onChange={(event) => setWanted(event.currentTarget.value)} />
            <button type="submit" disabled={isBusy}>
              Make it
            </button>
          </div>
        </>
      )}
      {wrong && (
        <p className="wrong" role="alert">
          {wrong}
        </p>
      )}
      <div className="publish-buttons">
        <button type="button" className={user ? "act" : undefined} onClick={close}>
          {user ? "Done" : "Cancel"}
        </button>
        {!user && (
          <a className="button is-main" href="/account">
            Sign in
          </a>
        )}
      </div>
    </Window>
  );
}

/** The collections that a shared team is in, if there are any. */
export function InCollections({ id }: { id: string }) {
  const [all, setAll] = useState<{ id: string; name: string; by: string }[]>([]);
  // The page is as good without them
  useEffect(() => void askCollectionsWith({ data: { id } }).then(setAll, console.error), [id]);
  if (all.length === 0) return null;
  return (
    <section>
      <h2 className="aside-title">In these collections</h2>
      <ul className="links">
        {all.map((it) => (
          <li key={it.id}>
            <a href={linkTo("collections", it.id)}>
              <span>
                <b>{it.name}</b>
                <small>by {it.by}</small>
              </span>
            </a>
          </li>
        ))}
      </ul>
    </section>
  );
}
