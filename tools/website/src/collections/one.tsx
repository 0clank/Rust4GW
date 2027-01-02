// One collection of teams: /collections/k3x9…, and ours as /collections/vanquish-cantha

import { useEffect, useMemo, useRef, useState } from "react";
import { me } from "../account/me";
import { useDoing } from "../account/sign-in";
import { judgeThisCollection } from "../admin/calls";
import type { Game } from "../build-editor/numbers";
import { readTeam, type Team } from "../build-editor/team";
import { nameOfPlace, linkToPlace, rateOf, sharesOf } from "../leaderboard/words";
import { Classes } from "../measured/maps";
import { askShared } from "../shared/calls";
import { dayOf, Stars } from "../shared/list";
import { Members, readGame } from "../shared/one";
import { ANY_MAP, MOST_WHY, type SharedRow } from "../shared/shared";
import type { MapOf } from "../site/data";
import { LoadingPart } from "../site/loading";
import { linkTo, nameOfMap } from "../site/now";
import { useOwned } from "../site/owned";
import { Icon, Sign } from "../site/ui";
import { clock, count, whyOf } from "../site/words";
import { OpenButton } from "../team-finder/open";
import { addThis, askCollection, askTeamsIn, changeThis, copyThis, deleteThis, reportThis, saveThis } from "./calls";
import { MOST_COLLECTION_NAME, MOST_COLLECTION_NOTE, MOST_TEAM_NOTE, type Collection, type TeamIn } from "./collections";
import { takeAll } from "./take";
import { vanquishOf } from "./vanquish";

/** The teams themselves, which only come once somebody wants to see one. */
interface Inside {
  game: Game;
  contents: Record<string, unknown>;
}

export function CollectionPage({ one: first, maps }: { one: Collection; maps: readonly MapOf[] }) {
  const [one, setOne] = useState(first);
  const [isChanging, setChanging] = useState(false);
  const inside = useRef<Promise<Inside> | null>(null);
  useEffect(() => void (document.title = `${one.name} - Rust4GW`), [one.name]);
  const read = () => {
    inside.current ??= Promise.all([readGame(), askTeamsIn({ data: { id: one.id } })]).then(([game, text]) => ({ game, contents: (JSON.parse(text) ?? {}) as Record<string, unknown> }));
    inside.current.catch(() => (inside.current = null));
    return inside.current;
  };
  const again = async () => {
    const now = await askCollection({ data: { id: one.id } });
    inside.current = null;
    if (now) setOne(now);
  };
  return (
    <main className="shared-one is-collection">
      {isChanging ? <Change one={one} maps={maps} done={async () => (await again(), setChanging(false))} cancel={() => setChanging(false)} /> : <Shown one={one} maps={maps} read={read} />}
      <aside className="pane">
        <Take one={one} read={read} set={setOne} />
        {one.isMine && !isChanging && <AddShared one={one} maps={maps} added={again} />}
        {one.isMine ? <Own one={one} isChanging={isChanging} change={() => setChanging(true)} /> : one.by !== null && me().user && <Judge one={one} set={setOne} />}
      </aside>
    </main>
  );
}

const linkOf = (it: TeamIn, maps: readonly MapOf[]) => it.link ?? (it.shared ? linkTo("teams", it.shared) : linkToPlace(it, maps, it.tested ?? undefined));

function Shown({ one, maps, read }: { one: Collection; maps: readonly MapOf[]; read: () => Promise<Inside> }) {
  const [vanquished, tick] = useOwned("vanquished");
  const vanquishes = useMemo(() => vanquishOf(maps), [maps]);
  const slugs = one.teams.map((it) => (it.mode === "hard" && !it.farm ? (vanquishes.get(it.map) ?? null) : null));
  const all = [...new Set(slugs.filter((it) => it !== null))];
  const done = all.filter((it) => vanquished.has(it)).length;
  return (
    <section className="pane">
      <div className="head">
        <h1>{one.name}</h1>
        {one.by === null && <span className="last quiet">our own</span>}
      </div>
      <p className="about">
        {count(one.teams.length, "team")} by <b>{one.by ?? "Rust4GW"}</b>.{one.changedAt !== null && ` Changed ${dayOf(one.changedAt)}${one.saved > 0 ? `, saved by ${count(one.saved, "person", "people")}` : ""}.`}
        {one.missing.length > 0 && ` There is none yet for ${one.missing.length} more, which are named below.`}
      </p>
      {one.isHidden && <p className="wrong about">An admin has hidden this. Only you and admins can see it.</p>}
      {one.note && <p className="note-text">{one.note}</p>}
      {all.length > 1 && (
        <p className="done-so-far">
          <span className="bar" style={{ "--part": `${(done / all.length) * 100}%` }} />
          {done === all.length ? "You have vanquished all of these maps" : `You have vanquished ${done} of these ${all.length} maps. Tick those that you have done.`} <a href="/progress">My progress</a>
        </p>
      )}
      {one.teams.length === 0 ? (
        <p className="empty">{one.isMine ? "There is no team in it yet. Look for one beside this, or choose \"Add to a collection\" at any team. As long as it is empty, only you see it in the list." : "There is no team in it."}</p>
      ) : (
        <ol className="teams-in">
          {one.teams.map((it, at) => (
            <TeamLine key={it.id} of={it} maps={maps} read={read} vanquish={slugs[at]!} isDone={slugs[at] !== null && vanquished.has(slugs[at]!)} tick={tick} />
          ))}
        </ol>
      )}
      {one.missing.length > 0 && (
        <p className="note-text quiet">
          {`There is no team yet for ${one.missing.join(", ")}: nobody has recorded the foes there in hard mode, or no team of ours wins.`} <a href="/recordings">Send in a recording</a> to change that.
        </p>
      )}
    </section>
  );
}

function TeamLine({ of, maps, read, vanquish, isDone, tick }: { of: TeamIn; maps: readonly MapOf[]; read: () => Promise<Inside>; vanquish: string | null; isDone: boolean; tick: (slug: string, is: boolean) => void }) {
  const [isOpen, setOpen] = useState(false);
  const { result } = of;
  const map = maps.find((it) => it.id === of.map);
  return (
    <li className={isDone ? "is-done" : undefined}>
      <div className="line-of">
        <button type="button" className="bare" aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}>
          <span className="title">
            <b>{nameOfPlace(of, maps)}</b>
            {of.map !== ANY_MAP && <span className="quiet">, {of.mode}</span>}
          </span>
          <span className="who">
            {of.name}
            {of.by && <span className="quiet"> by {of.by}</span>}
          </span>
          <Classes of={of.classes} />
          <span className="how">
            {result ? (
              <span className={rateOf(result) >= 0.75 ? "good" : "fair"} title={`${sharesOf(result)} runs`}>
                {Math.round(rateOf(result) * 100)}%{result.seconds !== null && <span className="quiet">, {clock(result.seconds)}</span>}
              </span>
            ) : (
              of.shared && <Stars {...of} />
            )}
          </span>
          <Sign of={isOpen ? "down" : "right"} size={16} />
        </button>
        {vanquish && (
          <label className="check" title={`I have vanquished ${map ? nameOfMap(map) : "this map"}`}>
            <input type="checkbox" checked={isDone} onChange={(event) => tick(vanquish, event.currentTarget.checked)} />
            <span className="unseen">I have vanquished {map ? nameOfMap(map) : "this map"}</span>
          </label>
        )}
      </div>
      {of.note && <p className="note-of">{of.note}</p>}
      {isOpen && <Opened of={of} link={linkOf(of, maps)} read={read} />}
    </li>
  );
}

function Opened({ of, link, read }: { of: TeamIn; link: string; read: () => Promise<Inside> }) {
  const [shown, setShown] = useState<{ game: Game; team: Team } | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => {
    read().then(
      ({ game, contents }) => {
        const team = readTeam(game.basics, contents[of.id]);
        if (team) setShown({ game, team });
        else setFailed("This team is not there any more.");
      },
      (error: unknown) => setFailed(whyOf(error)),
    );
  }, []);
  if (!shown) return failed ? <p className="wrong about">{failed}</p> : <LoadingPart what="Loading the team" />;
  return (
    <div className="opened-in">
      <Members game={shown.game} members={shown.team.members} />
      <div className="row">
        <OpenButton game={shown.game} team={shown.team} text="Open in the build editor" />
        <a className="button" href={link}>
          {of.shared ? "Its page" : "See how it does"}
        </a>
      </div>
    </div>
  );
}

/** What everybody can do with a collection. */
function Take({ one, read, set }: { one: Collection; read: () => Promise<Inside>; set: (one: Collection) => void }) {
  const { isBusy, wrong, act } = useDoing();
  const [said, setSaid] = useState("");
  const { user } = me();
  const take = () =>
    act(async () => {
      const { game, contents } = await read();
      const added = takeAll(game, one.teams.map((it) => contents[it.id]));
      setSaid(added === 0 ? "All of them are in your build editor already, under Open." : `${count(added, "team is", "teams are")} in your build editor now, under Open.`);
    });
  const save = () =>
    act(async () => {
      await saveThis({ data: { id: one.id, isSaved: !one.isSaved } });
      set({ ...one, isSaved: !one.isSaved, saved: one.saved + (one.isSaved ? -1 : 1) });
    });
  const link = () => act(async () => (await navigator.clipboard.writeText(location.origin + linkTo("collections", one.id)), setSaid("The link is copied.")));
  const copy = () => act(async () => location.assign(linkTo("collections", await copyThis({ data: { id: one.id } }))));
  return (
    <>
      <div className="card-buttons">
        <button type="button" className="button is-main" disabled={isBusy || one.teams.length === 0} onClick={() => void take()}>
          Save all to my teams
        </button>
        <button type="button" className="button" onClick={() => void link()}>
          Copy link
        </button>
        {one.by !== null && !one.isMine && user && (
          <button type="button" className="button" aria-pressed={one.isSaved} disabled={isBusy} onClick={() => void save()}>
            {one.isSaved ? <><Icon of="check" /> Saved to find it again</> : "Save to find it again"}
          </button>
        )}
        {!one.isMine && user && (
          <button type="button" className="button" disabled={isBusy || one.teams.length === 0} onClick={() => void copy()}>
            Make my own version
          </button>
        )}
        {!user && (
          <p className="quiet">
            <a href="/account">Sign in</a> to save it, or to make your own.
          </p>
        )}
      </div>
      {(said || wrong) && (
        <p className={wrong ? "wrong about" : "good about"} role="status">
          {wrong || said}
        </p>
      )}
    </>
  );
}

/** So many shared teams are offered at once. */
const OFFERED = 6;

/** Looks for a shared team and puts it into one's own collection. */
function AddShared({ one, maps, added }: { one: Collection; maps: readonly MapOf[]; added: () => Promise<void> }) {
  const [all, setAll] = useState<SharedRow[] | null>(null);
  const [text, setText] = useState("");
  const { isBusy, wrong, act } = useDoing();
  const load = () => all === null && void act(async () => setAll(await askShared()));
  const names = useMemo(() => new Map(maps.map((it) => [it.id, nameOfMap(it)])), [maps]);
  const words = text.toLowerCase().split(/\s+/).filter((it) => it !== "");
  const has = new Set(one.teams.map((it) => it.shared));
  const found = (all ?? []).filter((it) => !has.has(it.id) && words.every((word) => `${it.name} ${it.by} ${names.get(it.map) ?? ""}`.toLowerCase().includes(word))).slice(0, OFFERED);
  const add = (it: SharedRow) => act(async () => (await addThis({ data: { id: one.id, team: { shared: it.id } } }), await added()));
  return (
    <section className="add-shared">
      <h2 className="aside-title">Add a team</h2>
      <label className="search-field">
        <Sign of="search" size={16} />
        <input type="search" aria-label="Look for a shared team" placeholder="Name, player or map" autoComplete="off" spellCheck={false} value={text} onFocus={load} onChange={(event) => setText(event.currentTarget.value)} />
      </label>
      {all && (
        <ul>
          {found.map((it) => (
            <li key={it.id}>
              <span>
                <b>{it.name}</b>
                <small>{`by ${it.by}, ${it.map === ANY_MAP ? "any map" : `${names.get(it.map) ?? "a map"}, ${it.mode}`}`}</small>
              </span>
              <button type="button" disabled={isBusy} onClick={() => void add(it)}>
                Add
              </button>
            </li>
          ))}
        </ul>
      )}
      {all && found.length === 0 && <p className="quiet about">{words.length > 0 ? "No other shared team is like that." : "All shared teams are in it."}</p>}
      {wrong && <p className="wrong about">{wrong}</p>}
      <p className="quiet about">
        The best teams of each map are on the <a href="/leaderboard/maps">leaderboards</a>. Click on one, and then on "Add to a collection".
      </p>
    </section>
  );
}

function Own({ one, isChanging, change }: { one: Collection; isChanging: boolean; change: () => void }) {
  const { isBusy, wrong, act } = useDoing();
  const [isSure, setSure] = useState(false);
  const remove = () => act(async () => (await deleteThis({ data: { id: one.id } }), location.assign(linkTo("collections", null))));
  return (
    <div className="card-buttons">
      {!isChanging && (
        <button type="button" className="button" onClick={change}>
          Change it
        </button>
      )}
      <button type="button" className="button danger" disabled={isBusy} onClick={() => (isSure ? void remove() : setSure(true))}>
        {isSure ? "Yes, delete the collection" : "Delete it"}
      </button>
      {wrong && <p className="wrong">{wrong}</p>}
      <p className="quiet">The teams stay where they are when you delete it.</p>
    </div>
  );
}

/** The name, the words and the order of one's own collection. */
function Change({ one, maps, done, cancel }: { one: Collection; maps: readonly MapOf[]; done: () => Promise<void>; cancel: () => void }) {
  const [name, setName] = useState(one.name);
  const [note, setNote] = useState(one.note);
  const [teams, setTeams] = useState(one.teams);
  const { isBusy, wrong, act } = useDoing();
  const move = (at: number, by: number) => {
    const next = [...teams];
    const [it] = next.splice(at, 1);
    next.splice(at + by, 0, it!);
    setTeams(next);
  };
  const save = () =>
    act(async () => {
      const stays = new Set(teams.map((it) => it.id));
      const without = one.teams.map((it) => it.id).filter((it) => !stays.has(it));
      await changeThis({ data: { id: one.id, name, note, teams: teams.map(({ id, note }) => ({ id, note })), without } });
      await done();
    });
  return (
    <form
      className="pane change-one"
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <div className="head">
        <h1>Change the collection</h1>
      </div>
      <div className="fields">
        <label className="choose">
          <span>Name</span>
          <input type="text" required maxLength={MOST_COLLECTION_NAME} value={name} onChange={(event) => setName(event.currentTarget.value)} />
        </label>
        <label className="choose">
          <span>What it is for</span>
          <textarea rows={4} maxLength={MOST_COLLECTION_NOTE} value={note} onChange={(event) => setNote(event.currentTarget.value)} />
        </label>
      </div>
      <ol className="teams-in">
        {teams.map((it, at) => (
          <li key={it.id}>
            <div className="line-of">
              <span className="title">
                <b>{it.name}</b>
                <small>{it.map === ANY_MAP ? "Any map" : `${nameOfPlace(it, maps)}, ${it.mode}`}</small>
              </span>
              <span className="moves">
                <button type="button" className="icon-only" aria-label={`Move ${it.name} up`} disabled={at === 0} onClick={() => move(at, -1)}>
                  <Icon of="up" />
                </button>
                <button type="button" className="icon-only" aria-label={`Move ${it.name} down`} disabled={at === teams.length - 1} onClick={() => move(at, 1)}>
                  <Icon of="down" />
                </button>
                <button type="button" className="icon-only danger" aria-label={`Take ${it.name} out`} onClick={() => setTeams(teams.filter((other) => other !== it))}>
                  <Icon of="close" />
                </button>
              </span>
            </div>
            <input type="text" aria-label={`Note about ${it.name}`} placeholder="Note about this team" maxLength={MOST_TEAM_NOTE} value={it.note} onChange={(event) => setTeams(teams.map((other) => (other === it ? { ...it, note: event.target.value } : other)))} />
          </li>
        ))}
      </ol>
      {wrong && (
        <p className="wrong about" role="alert">
          {wrong}
        </p>
      )}
      <div className="row">
        <button type="submit" className="act" disabled={isBusy}>
          Keep the changes
        </button>
        <button type="button" onClick={cancel}>
          Cancel
        </button>
      </div>
    </form>
  );
}

/** Admins decide by themselves, and everybody else tells them. */
function Judge({ one, set }: { one: Collection; set: (one: Collection) => void }) {
  const { isBusy, wrong, act } = useDoing();
  const [why, setWhy] = useState<string | null>(null);
  const [isSent, setSent] = useState(false);
  if (me().user?.isAdmin) {
    const hide = () => act(async () => (await judgeThisCollection({ data: { id: one.id, verdict: one.isHidden ? "show" : "hide" } }), set({ ...one, isHidden: !one.isHidden })));
    return (
      <div className="card-buttons">
        <button type="button" className="button danger" disabled={isBusy} onClick={() => void hide()}>
          {one.isHidden ? "Show it again" : "Hide it from everybody"}
        </button>
        {wrong && <p className="wrong">{wrong}</p>}
      </div>
    );
  }
  if (isSent) return <p className="about good">Thank you. An admin will look at it.</p>;
  if (why === null) {
    return (
      <div className="card-buttons">
        <button type="button" className="ghost" onClick={() => setWhy("")}>
          Something is wrong with this
        </button>
      </div>
    );
  }
  return (
    <form
      className="card-buttons"
      onSubmit={(event) => {
        event.preventDefault();
        void act(async () => (await reportThis({ data: { id: one.id, why } }), setSent(true)));
      }}
    >
      <label className="choose">
        <span>What should an admin know?</span>
        <textarea rows={3} required minLength={3} maxLength={MOST_WHY} value={why} onChange={(event) => setWhy(event.currentTarget.value)} />
      </label>
      {wrong && <p className="wrong">{wrong}</p>}
      <button type="submit" className="button" disabled={isBusy}>
        Tell an admin
      </button>
    </form>
  );
}
