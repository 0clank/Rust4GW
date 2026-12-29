import "../site/look.css";
import "../site/lists.css";
import "../team-finder/style.css";
import "./style.css";
import { useEffect, useMemo, useRef, useState } from "react";
import { OWNED, readOwned } from "../database/owned";
import { useArrived } from "../site/arrived";
import { Bar } from "../site/bar";
import { keep } from "../site/kept";
import { LoadingPart } from "../site/loading";
import { linkTo } from "../site/now";
import { Sign } from "../site/ui";
import { amount, count } from "../site/words";
import { buildAt, keepBuild } from "../team-finder/build";
import { ChooseBuild } from "../team-finder/choose";
import { HAVE, keepHave, readHave, type Have } from "../team-finder/have";
import { HaveList } from "../team-finder/have-list";
import { useKnown, type Known } from "../team-finder/known";
import { waysToPlay } from "../team-finder/teams";
import { useYours } from "../team-finder/yours";
import { changeName, changePassword, goToDiscord, signOut } from "./auth";
import { askAccount, askMine, forgetMe } from "./calls";
import { me, MOST_NAME, type Me } from "./me";
import { Form, GoodFor, NEW_PASSWORD, SignIn, useDoing } from "./sign-in";
import { clearHere, lastSync, syncNow, watchSync } from "./sync";

export function AccountPage() {
  const { user } = me();
  return (
    <>
      <Bar />
      <main className="account">
        <section className="pane">
          <div className="head">
            <h1>{user ? "Your account" : "Sign in"}</h1>
          </div>
          {user ? <Own user={user} /> : <SignIn />}
        </section>
        <section className="pane">
          <div className="head">
            <h2>{user ? "What you have" : "What an account is good for"}</h2>
          </div>
          {user ? <YourHave /> : <GoodFor />}
        </section>
      </main>
    </>
  );
}

function Own({ user }: { user: NonNullable<Me["user"]> }) {
  const [name, setName] = useState(user.name);
  const [saved, setSaved] = useState(user.name);
  const [about, setAbout] = useState<Awaited<ReturnType<typeof askAccount>> | null>(null);
  const [isChanging, setChanging] = useState(false);
  const [said, setSaid] = useState("");
  const { isBusy, wrong, act } = useDoing();
  const [, look] = useState(0);
  const { at, failed } = lastSync();
  const read = () => askAccount().then(setAbout, () => null);
  useEffect(() => {
    void read();
    return watchSync(() => {
      look((it) => it + 1);
      void read();
    });
  }, []);
  const leave = (isCleared: boolean) =>
    act(async () => {
      // What was changed a second ago has to go along
      await syncNow(user.id);
      if (isCleared && lastSync().failed) throw new Error("Not everything of this browser is in your account yet, so nothing was removed. Try it again in a minute.");
      await signOut();
      if (isCleared) clearHere();
      location.assign("/");
    });
  const download = () =>
    act(async () => {
      const link = document.createElement("a");
      link.href = URL.createObjectURL(new Blob([await askMine()], { type: "application/json" }));
      link.download = "rust4gw-account.json";
      link.click();
      URL.revokeObjectURL(link.href);
    });
  return (
    <div className="account-own">
      <form
        className="account-form"
        onSubmit={(event) => {
          event.preventDefault();
          void act(async () => {
            await changeName(name);
            setSaved(name);
            setSaid("Your new name is saved.");
          });
        }}
      >
        <label className="choose">
          <span>Name, which others see on what you share</span>
          <input value={name} maxLength={MOST_NAME} required onChange={(event) => setName(event.currentTarget.value)} />
        </label>
        {name !== saved && (
          <button type="submit" className="act" disabled={isBusy}>
            Save the name
          </button>
        )}
      </form>
      <dl className="facts">
        {user.email && (
          <div>
            <dt>Email</dt>
            <dd>{user.email}</dd>
          </div>
        )}
        <div>
          <dt>In your account</dt>
          <dd>{about ? `${count(about.teams, "team")}, ${count(about.ways, "way")}` : "…"}</dd>
        </div>
        <div>
          <dt>Recordings</dt>
          <dd>
            <a href="/recordings">{about && about.recordings > 0 ? `${amount(about.recordings)} sent in` : "Send some in"}</a>
          </dd>
        </div>
        <div>
          <dt>This browser</dt>
          <dd className={failed ? "wrong" : ""}>{failed ? `is not up to date. ${failed}` : at ? "is up to date" : "is asking"}</dd>
        </div>
        {me().ways.discord && about && (
          <div>
            <dt>Discord</dt>
            <dd>
              {about.hasDiscord ? (
                "connected"
              ) : (
                <button type="button" className="plain" onClick={() => void act(() => goToDiscord(true))}>
                  Connect it, to sign in with it too
                </button>
              )}
            </dd>
          </div>
        )}
      </dl>
      {(said || wrong) && <p className={wrong ? "wrong account-note" : "good account-note"}>{wrong || said}</p>}
      {isChanging && (
        <Form
          fields={[{ name: "now", label: "Password until now", kind: "password", fill: "current-password" }, NEW_PASSWORD]}
          button="Change the password"
          send={async (it) => {
            await changePassword(it.now!, it.new!);
            setChanging(false);
            setSaid("Your password is changed, and all other devices are signed out.");
          }}
        />
      )}
      <div className="card-buttons">
        {user.isAdmin && (
          <a className="button is-main" href="/admin">
            Open the admin dashboard
          </a>
        )}
        <button type="button" className="button" disabled={isBusy} onClick={() => void leave(false)}>
          Sign out
        </button>
        <button type="button" className="button" disabled={isBusy} onClick={() => void leave(true)}>
          Sign out and clear this browser
        </button>
        {about?.hasPassword && !isChanging && (
          <button type="button" className="button" onClick={() => setChanging(true)}>
            Change the password
          </button>
        )}
        <button type="button" className="button" disabled={isBusy} onClick={() => void download()}>
          Download all of my data
        </button>
        <DeleteButton act={act} />
      </div>
      <p className="account-note quiet">
        <a href="/privacy">What this website stores</a>
      </p>
    </div>
  );
}

function DeleteButton({ act }: { act: ReturnType<typeof useDoing>["act"] }) {
  const [isSure, setSure] = useState(false);
  const remove = () =>
    act(async () => {
      await forgetMe();
      await signOut().catch(() => null);
      location.assign("/");
    });
  if (!isSure) {
    return (
      <button type="button" className="button danger" onClick={() => setSure(true)}>
        Delete my account
      </button>
    );
  }
  return (
    <div className="account-sure">
      <p>Your account goes at once, with everything in it and everything that you have shared. Nobody can bring it back. What is in this browser stays.</p>
      <button type="button" className="button danger" onClick={() => void remove()}>
        Yes, delete it
      </button>
      <button type="button" className="button" onClick={() => setSure(false)}>
        Keep it
      </button>
    </div>
  );
}

function YourHave() {
  const { known, wrong } = useKnown();
  if (!known) return wrong ? <p className="empty wrong">{wrong}</p> : <LoadingPart what="Loading heroes and builds" />;
  return <HaveOf known={known} />;
}

function HaveOf({ known }: { known: Known }) {
  const { game } = known;
  const [have, setHave] = useState<Have>(() => readHave(""));
  const [owned, setOwned] = useState(readOwned);
  const [isChoosing, setChoosing] = useState(false);
  useArrived(HAVE, () => setHave(readHave("")));
  useArrived(OWNED, () => setOwned(readOwned()));
  const players = useMemo(() => waysToPlay(known), []);
  const yours = useYours(game, [], useRef(null));
  const build = useMemo(() => buildAt(game, have.build, players), [have.build]);
  const change = (next: Partial<Have>) => {
    const all = { ...have, ...next };
    keepHave(all);
    setHave(all);
  };
  return (
    <div className="haves">
      {isChoosing ? (
        <ChooseBuild
          game={game}
          players={players}
          yours={yours}
          now={build}
          choose={(build) => {
            if (build) keepBuild(build);
            change({ build: build?.address ?? null });
            setChoosing(false);
          }}
          close={() => setChoosing(false)}
        />
      ) : (
        <>
          <HaveList have={have} build={build} change={change} choose={() => setChoosing(true)} game={game} />
          <section className="part">
            <h3 className="with-count">
              Your elites
              <span>{owned.size}</span>
            </h3>
            {owned.size > 0 && (
              <button type="button" className="plain account-left" onClick={() => (keep(OWNED, []), setOwned(new Set()))}>
                I have none of them
              </button>
            )}
          </section>
          <a className="button is-main" href={linkTo("team-finder", null)}>
            <Sign of="cup" size={16} />
            Find teams with what I have
          </a>
        </>
      )}
    </div>
  );
}
