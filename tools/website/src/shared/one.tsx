// One team or way that somebody shares: /shared/k3x9…

import { useEffect, useState } from "react";
import { me } from "../account/me";
import { judgeThis } from "../admin/calls";
import { useDoing } from "../account/sign-in";
import type { Facts } from "../build-editor/facts";
import { linkTo as linkToEditor } from "../build-editor/link";
import { Game } from "../build-editor/numbers";
import { saveTeam } from "../build-editor/store";
import { readTeam, type Team } from "../build-editor/team";
import { MakeBot } from "../route-planner/bot";
import { linkOf, saveWay } from "../route-planner/store";
import { placeOfPart, readWay, secondsOf, type Way } from "../route-planner/way";
import type { MapOf, Outline } from "../site/data";
import { loadOutline } from "../site/load";
import { linkTo, nameOfMap } from "../site/now";
import { Sign } from "../site/ui";
import { capital, count } from "../site/words";
import { Bar as SkillBar } from "../team-finder/choose";
import { countCopy, rateThis, reportThis, takeThisBack } from "./calls";
import { dayOf, Stars } from "./list";
import { MOST_WHY, type SharedOne } from "./shared";

export async function readGame(): Promise<Game> {
  const answer = await fetch("/facts.json");
  if (!answer.ok) throw new Error("The facts about the game could not be loaded.");
  return new Game((await answer.json()) as Facts);
}

export function SharedPage({ one: first, maps }: { one: SharedOne; maps: readonly MapOf[] }) {
  const [one, setOne] = useState(first);
  const [game, setGame] = useState<Game | null>(null);
  const [said, setSaid] = useState("");
  const { wrong, act, isBusy } = useDoing();
  const place = maps.find((it) => it.id === one.map) ?? null;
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
  const rate = (stars: number) =>
    act(async () => {
      const own = one.own === stars ? null : stars;
      await rateThis({ data: { id: one.id, stars: own } });
      const [sum, ratings] = [(one.stars ?? 0) * one.ratings - (one.own ?? 0) + (own ?? 0), one.ratings - Number(one.own !== null) + Number(own !== null)];
      setOne({ ...one, own, ratings, stars: ratings === 0 ? null : sum / ratings });
    });
  const { user } = me();
  const entrance = way && (place?.from?.find((it) => it.outpost === way.from) ?? place?.from?.[0]);

  return (
    <main className="shared-one">
      <section className="pane">
        <div className="head">
          <h1>{one.name}</h1>
          <span className="last">
            <Stars {...one} />
          </span>
        </div>
        <p className="about">
          {one.kind === "team" ? "A team" : "A farm route"} by <b>{one.by}</b> for {place ? <a href={linkTo("map-viewer", null, { map: place.slug, mode: one.mode })}>{nameOfMap(place)}</a> : "a map"}, {one.mode} mode. {capital(dayOf(one.changedAt))}, copied {count(one.copies, "time")}.
        </p>
        {one.isHidden && <p className="wrong about">An admin has hidden this. Only you and admins can see it.</p>}
        {one.note && <p className="note-text">{one.note}</p>}
        {team && team.notes !== "" && team.notes !== one.note && <p className="note-text quiet">{team.notes}</p>}
        {way && <WayPicture way={way} />}
        {game && team && <Members game={game} team={team} />}
      </section>
      <aside className="pane">
        <div className="card-buttons">
          <button type="button" className="button is-main" disabled={isBusy || !team} onClick={() => void open()}>
            {one.kind === "team" ? "Open in the build editor" : "Open in the route planner"}
          </button>
          <button type="button" className="button" disabled={isBusy || !team} onClick={() => void save()}>
            {one.kind === "team" ? "Save to my teams" : "Save to my ways"}
          </button>
          {game && way && entrance && <MakeBot game={game} way={way} entrance={entrance} seconds={secondsOf(way.steps, entrance.back)} said={setSaid} />}
        </div>
        {(said || wrong) && <p className={wrong ? "wrong about" : "good about"}>{wrong || said}</p>}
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
          </div>
        )}
        {one.isMine ? <TakeBack one={one} /> : user && !user.isAdmin && <Report one={one} />}
        {user?.isAdmin && <Hide one={one} hidden={(isHidden) => setOne({ ...one, isHidden })} />}
      </aside>
    </main>
  );
}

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

function Members({ game, team }: { game: Game; team: Team }) {
  return (
    <ul className="shared-members">
      {team.members.map((it, at) => (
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

/** The ground of the map with the way on it, and a pin for each step that does more than to walk. */
function WayPicture({ way }: { way: Way }) {
  const [ground, setGround] = useState<Outline | null>(null);
  useEffect(() => void loadOutline(way.map).then(setGround, () => null), []);
  if (!ground) return null;
  const parts = way.steps.flatMap((it) => it.parts);
  // Where the heroes stay is no place that the player goes to
  const points = parts.flatMap((it) => (it.do === "walk" ? it.points : (placeOfPart(it) ? [placeOfPart(it)!] : [])));
  if (points.length === 0) return null;
  const [xs, ys] = [points.map(([x]) => x), points.map(([, y]) => y)];
  const room = 1_500;
  const [west, east, south, north] = [Math.min(...xs) - room, Math.max(...xs) + room, Math.min(...ys) - room, Math.max(...ys) + room];
  const pins = parts.flatMap((it) => (it.do !== "walk" && "at" in it ? [it] : []));
  const size = Math.max(east - west, north - south) / 90;
  return (
    <svg className="way-picture" viewBox={`${west} ${-north} ${east - west} ${north - south}`} role="img" aria-label="The way on its map">
      <g transform="scale(1 -1)">
        <path className="ground" d={ground.path} />
        <polyline className="way" points={points.map((it) => it.join(" ")).join(" ")} />
        {pins.map(({ at: [x, y] }, at) => (
          <circle key={at} className="pin" cx={x} cy={y} r={size} />
        ))}
      </g>
    </svg>
  );
}

function TakeBack({ one }: { one: SharedOne }) {
  const { wrong, act } = useDoing();
  const [isSure, setSure] = useState(false);
  const take = () => act(async () => (await takeThisBack({ data: { id: one.id } }), location.assign(linkTo("shared", null, { mine: "1" }))));
  return (
    <div className="card-buttons">
      <button type="button" className="button danger" onClick={() => (isSure ? void take() : setSure(true))}>
        {isSure ? "Yes, take it back with its stars" : "Take it back"}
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
