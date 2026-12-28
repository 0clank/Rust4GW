// Everybody who has an account, and what an admin can do with them: /admin/users

import { useEffect, useState } from "react";
import { me } from "../account/me";
import { useDoing } from "../account/sign-in";
import { dayOf } from "../shared/list";
import { Sign } from "../site/ui";
import { amount, count } from "../site/words";
import type { Change, UserRow } from "./admin";
import { askPasswordLink, askUsers, changeThisUser } from "./calls";
import { useAnswer } from "./page";

/** Milliseconds after the last letter until the server is asked. */
const WRITTEN = 250;

export function UsersPart() {
  const [text, setText] = useState("");
  const [wanted, want] = useState("");
  const [open, setOpen] = useState<string | null>(null);
  useEffect(() => {
    const timer = setTimeout(() => want(text), WRITTEN);
    return () => clearTimeout(timer);
  }, [text]);
  const { answer: rows, failed, again } = useAnswer(() => askUsers({ data: { text: wanted } }), [wanted]);
  return (
    <>
      <div className="admin-row">
        <label className="search-field">
          <Sign of="search" size={16} />
          <input type="search" aria-label="Name or email" placeholder="Name or email" autoComplete="off" spellCheck={false} value={text} onChange={(event) => setText(event.currentTarget.value)} />
        </label>
        <span className="quiet" role="status">
          {rows && count(rows.length, "account")}
        </span>
      </div>
      {failed && <p className="wrong">{failed}</p>}
      <section className="pane people">
        {rows?.length === 0 ? (
          <p className="empty">Nobody is called like that.</p>
        ) : (
          <table>
            <thead>
              <tr>
                <th>Name</th>
                <th className="on-pc">Signs in with</th>
                <th className="on-pc number">Since</th>
                <th className="number">Last here</th>
                <th className="on-pc number">Stored</th>
                <th className="on-pc number">Shared</th>
              </tr>
            </thead>
            <tbody>
              {(rows ?? []).map((it) => (
                <Person key={it.id} of={it} isOpen={it.id === open} toggle={() => setOpen(it.id === open ? null : it.id)} again={again} />
              ))}
            </tbody>
          </table>
        )}
      </section>
      <p className="quiet admin-hint">"Last here" is only right to the day, and "Stored" counts teams, routes and what somebody has. Nobody can see here what is in them.</p>
    </>
  );
}

function Person({ of, isOpen, toggle, again }: { of: UserRow; isOpen: boolean; toggle: () => void; again: () => Promise<void> }) {
  const ways = [...(of.email ? [of.email] : []), ...(of.hasDiscord ? ["Discord"] : [])].join(", ");
  return (
    <>
      <tr className={isOpen ? "is-open" : undefined} onClick={toggle}>
        <td>
          <button type="button" className="bare" aria-expanded={isOpen}>
            <b>{of.name}</b>
            {of.isAdmin && <small className="good"> Admin</small>}
            {of.isBlocked && <small className="bad"> Blocked</small>}
            <small className="on-phone">{ways}</small>
          </button>
        </td>
        <td className="on-pc">
          {ways}
          {of.email && !of.isConfirmed && <small className="quiet"> not confirmed</small>}
        </td>
        <td className="on-pc number">{dayOf(of.joined)}</td>
        <td className="number">{of.seen === null ? <span className="quiet">signed out</span> : dayOf(of.seen)}</td>
        <td className="on-pc number">{amount(of.stored)}</td>
        <td className="on-pc number">{amount(of.shared)}</td>
      </tr>
      {isOpen && (
        <tr className="opened">
          <td colSpan={6}>
            <Actions of={of} again={again} />
          </td>
        </tr>
      )}
    </>
  );
}

function Actions({ of, again }: { of: UserRow; again: () => Promise<void> }) {
  const { isBusy, wrong, act } = useDoing();
  const [isSure, setSure] = useState(false);
  const [link, setLink] = useState("");
  if (of.id === me().user?.id) return <p className="quiet admin-hint">This is you. Your own account is on <a href="/account">your account page</a>.</p>;
  const change = (change: Change) => act(async () => (await changeThisUser({ data: { id: of.id, change } }), await again()));
  const button = (name: string, what: Change) => (
    <button type="button" disabled={isBusy} onClick={() => void change(what)}>
      {name}
    </button>
  );
  return (
    <div className="actions">
      {isSure ? (
        <>
          <p>The account goes at once, with everything in it and all that {of.name} has shared.</p>
          <button type="button" className="danger" disabled={isBusy} onClick={() => void change("delete")}>
            Yes, delete it
          </button>
          <button type="button" onClick={() => setSure(false)}>
            Keep it
          </button>
        </>
      ) : (
        <>
          {of.isBlocked ? button("Unblock", "unblock") : button("Block", "block")}
          {of.isAdmin ? button("Take the admin role away", "no admin") : button("Make an admin", "make admin")}
          {of.email && !of.isConfirmed && button("Confirm the email", "confirm")}
          {of.email && (
            <button type="button" disabled={isBusy} onClick={() => void act(async () => setLink(await askPasswordLink({ data: { id: of.id } })))}>
              Link for a new password
            </button>
          )}
          <button type="button" className="danger" onClick={() => setSure(true)}>
            Delete
          </button>
        </>
      )}
      {link && (
        <label className="choose">
          <span>Send this link to {of.name}. It works once, and for a day.</span>
          <input readOnly value={link} onFocus={(event) => event.currentTarget.select()} />
        </label>
      )}
      {wrong && (
        <p className="wrong" role="alert">
          {wrong}
        </p>
      )}
    </div>
  );
}
