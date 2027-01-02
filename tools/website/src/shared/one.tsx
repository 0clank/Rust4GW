// One team or way that somebody shares: /teams/k3x9…

import { Fragment, useEffect, useState } from "react";
import { me } from "../account/me";
import { judgeThis } from "../admin/calls";
import { useDoing } from "../account/sign-in";
import { linkTo as linkToEditor } from "../build-editor/link";
import { Game } from "../build-editor/numbers";
import { saveTeam } from "../build-editor/store";
import { readTeam, type Member } from "../build-editor/team";
import { AddTo, InCollections } from "../collections/add";
import { legsOfWay } from "../community/drawn";
import { Legs } from "../community/legs";
import { placesFrom } from "../community/places";
import { CommentsOn } from "../comments/said";
import type { Place } from "../leaderboard/leaderboard";
import { MakeBot } from "../route-planner/bot";
import { linkOf, saveWay } from "../route-planner/store";
import { legsOf, readWay, secondsOf } from "../route-planner/way";
import type { MapOf } from "../site/data";
import { loadFacts } from "../site/load";
import { linkTo, nameOfMap } from "../site/now";
import { Sign } from "../site/ui";
import { capital, count } from "../site/words";
import { Bar as SkillBar } from "../team-finder/choose";
import { OpenButton } from "../team-finder/open";
import { countCopy, rateThis, reportThis, takeThisBack } from "./calls";
import { dayOf, Stars } from "./list";
import { Notes } from "./notes";
import { KINDS, MOST_WHY, type SharedOne } from "./shared";
import { Simulated } from "./simulated";

export const readGame = async (): Promise<Game> => new Game(await loadFacts());

export function SharedPage({ one: first, maps }: { one: SharedOne; maps: readonly MapOf[] }) {
  const [one, setOne] = useState(first);
  const [game, setGame] = useState<Game | null>(null);
  const [said, setSaid] = useState("");
  const { wrong, act, isBusy } = useDoing();
  const placeWith = (id: number) => maps.find((it) => it.id === id) ?? null;
  const place = placeWith(one.map);
  useEffect(() => {
    document.title = `${one.name} - Rust4GW`;
    void act(async () => setGame(await readGame()));
  }, []);
  const way = game && one.kind === "way" ? readWay(game, one.content) : null;
  const team = game && (way ? way.team : readTeam(game.basics, one.content));

  const count1 = () => countCopy({ data: { id: one.id } }).catch(() => null);
  const open = () =>
    act(async () => {
      if (!game || !team) return;
      const link = way ? await linkOf(game, way, place?.slug ?? "") : `/build-editor${await linkToEditor(game, { team, simulation: null })}`;
      await count1();
      location.assign(link);
    });
  const save = () =>
    act(async () => {
      if (!game || !team) return;
      if (way) saveWay(game, way);
      else if (!saveTeam(game.basics, team)) throw new Error("This browser keeps nothing.");
      await count1();
      setSaid(way ? "It is in the route planner now, under Open." : "It is in the build editor now, under Open.");
    });
  const placeOf = placesFrom(maps, {});
  /** All maps that it goes over, each once. */
  const places = way ? [...new Set(legsOf(way).map((it) => it.map))].map(placeWith) : [place];
  const entrance = way && (place?.from?.find((it) => it.outpost === way.from) ?? place?.from?.[0]);

  return (
    <main className={way ? "shared-one is-route" : "shared-one"}>
      <section className="pane">
        <div className="head">
          <h1>{one.name}</h1>
          <span className="last">
            <Stars {...one} />
          </span>
        </div>
        <p className="about">
          {one.kind === "team" ? "A team" : "A farm route"} by <b>{one.by}</b> for{" "}
          {places.map((it, at) => (
            <Fragment key={at}>
              {at === 0 ? "" : at === places.length - 1 ? " and " : ", "}
              {it ? <a href={linkTo("map-viewer", null, { map: it.slug, mode: one.mode })}>{nameOfMap(it)}</a> : "a map"}
            </Fragment>
          ))}
          , {one.mode} mode. {capital(dayOf(one.changedAt))}, copied {count(one.copies, "time")}.
        </p>
        {one.isHidden && <p className="wrong about">An admin has hidden this. Only you and admins can see it.</p>}
        {one.note && <Notes text={one.note} />}
        {team && team.notes !== "" && team.notes !== one.note && <Notes text={team.notes} isQuiet />}
        {game && way && <Legs legs={legsOfWay(game, way, placeOf, entrance?.back ?? null)} first={entrance ? { map: way.map, points: [entrance.back] } : null} again={null} placeOf={placeOf} />}
        {game && team && one.kind === "team" && <Members game={game} members={team.members} />}
      </section>
      <aside className="pane">
        <div className="card-buttons">
          <button type="button" className="button is-main" disabled={isBusy || !team} onClick={() => void open()}>
            {one.kind === "team" ? "Open in the build editor" : "Open in the route planner"}
          </button>
          <button type="button" className="button" disabled={isBusy || !team} onClick={() => void save()}>
            {one.kind === "team" ? "Save to my teams" : "Save to my ways"}
          </button>
          {game && team && <OpenButton game={game} team={team} to="shopping-list" isMain={false} text="What you still need for it" />}
          {one.kind === "team" && <AddTo team={{ shared: one.id }} name={one.name} />}
          {game && way && entrance && <MakeBot game={game} way={way} entrance={entrance} seconds={secondsOf(way, entrance.back)} said={setSaid} />}
        </div>
        {(said || wrong) && <p className={wrong ? "wrong about" : "good about"}>{wrong || said}</p>}
        {game && way && (
          <section>
            <h2>The team</h2>
            <Members game={game} members={way.team.members} />
          </section>
        )}
        <Judge one={one} set={setOne} />
      </aside>
      {game && team && one.teamId !== null && <HowItWent id={one.id} teamId={one.teamId} place={{ map: one.map, farm: team.farm, mode: one.mode }} game={game} maps={maps} />}
    </main>
  );
}

/** What others think of it, and what its owner and the admins can do. */
export function Judge({ one, set }: { one: SharedOne; set: (one: SharedOne) => void }) {
  const { user } = me();
  const { wrong, act } = useDoing();
  const rate = (stars: number) =>
    act(async () => {
      const own = one.own === stars ? null : stars;
      await rateThis({ data: { id: one.id, stars: own } });
      const [sum, ratings] = [(one.stars ?? 0) * one.ratings - (one.own ?? 0) + (own ?? 0), one.ratings - Number(one.own !== null) + Number(own !== null)];
      set({ ...one, own, ratings, stars: ratings === 0 ? null : sum / ratings });
    });
  return (
    <>
      {!one.isMine && (
        <div className="rate">
          <h2>{one.own === null ? "How good is it?" : "Your stars"}</h2>
          {user ? (
            <div className="rate-stars" role="group" aria-label="Your stars">
              {[1, 2, 3, 4, 5].map((it) => (
                <button key={it} type="button" className="ghost" aria-label={count(it, "star")} aria-pressed={it <= (one.own ?? 0)} onClick={() => void rate(it)}>
                  <Sign of="star" size={22} />
                </button>
              ))}
            </div>
          ) : (
            <p>
              <a href="/account">Sign in</a> to rate it.
            </p>
          )}
          {wrong && <p className="wrong">{wrong}</p>}
        </div>
      )}
      {one.kind === "team" && <InCollections id={one.id} />}
      {one.isMine ? <TakeBack one={one} /> : user && !user.isAdmin && <Report one={one} />}
      {user?.isAdmin && <Hide one={one} hidden={(isHidden) => set({ ...one, isHidden })} />}
    </>
  );
}

const HowItWent = ({ id, teamId, place, game, maps }: { id: string; teamId: string; place: Place; game: Game; maps: readonly MapOf[] }) => (
  <section className="pane" aria-label="How it went">
    <CommentsOn about={{ shared: id }} places={[place]} maps={maps} beside={<Simulated teamId={teamId} place={place} game={game} maps={maps} />} />
  </section>
);

/** Admins decide by themselves, so they do not have to report anything. */
function Hide({ one, hidden }: { one: SharedOne; hidden: (is: boolean) => void }) {
  const { isBusy, wrong, act } = useDoing();
  const change = () => act(async () => (await judgeThis({ data: { id: one.id, verdict: one.isHidden ? "show" : "hide" } }), hidden(!one.isHidden)));
  return (
    <div className="card-buttons">
      <button type="button" className="button danger" disabled={isBusy} onClick={() => void change()}>
        {one.isHidden ? "Show it again" : "Hide it from everybody"}
      </button>
      {wrong && <p className="wrong">{wrong}</p>}
    </div>
  );
}

export function Members({ game, members }: { game: Game; members: readonly Member[] }) {
  return (
    <ul className="shared-members">
      {members.map((it, at) => (
        <li key={at}>
          <span>
            <b>{it.name}</b>
            <small>{[it.profession, it.secondary].filter((it) => it !== null).map(capital).join(" and ")}</small>
          </span>
          <SkillBar game={game} member={it} />
        </li>
      ))}
    </ul>
  );
}

function TakeBack({ one }: { one: SharedOne }) {
  const { wrong, act } = useDoing();
  const [isSure, setSure] = useState(false);
  const take = () => act(async () => (await takeThisBack({ data: { id: one.id } }), location.assign(linkTo(KINDS[one.kind].page, null, { mine: "1" }))));
  return (
    <div className="card-buttons">
      <button type="button" className="button danger" onClick={() => (isSure ? void take() : setSure(true))}>
        {isSure ? `Yes, take it back with its stars${one.kind === "team" ? " and comments" : ""}` : "Take it back"}
      </button>
      {wrong && <p className="wrong">{wrong}</p>}
      <p className="quiet">To change it, open it, change it, and share it again under the same name.</p>
    </div>
  );
}

function Report({ one }: { one: SharedOne }) {
  const [isOpen, setOpen] = useState(false);
  const [why, setWhy] = useState("");
  const [isSent, setSent] = useState(false);
  const { wrong, act, isBusy } = useDoing();
  if (isSent) return <p className="about good">Thank you. An admin will look at it.</p>;
  if (!isOpen) {
    return (
      <div className="card-buttons">
        <button type="button" className="ghost" onClick={() => setOpen(true)}>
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
