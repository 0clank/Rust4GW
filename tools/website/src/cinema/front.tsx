// The front page of the cinema: a run of the best team of each mission, and the films that are still on the server.

import { useEffect, useState } from "react";
import { me } from "../account/me";
import { useAnswer } from "../admin/page";
import { Game } from "../build-editor/numbers";
import { MODES } from "../build-editor/team";
import { askPlaces } from "../leaderboard/calls";
import type { Place, Placed, PlaceRow } from "../leaderboard/leaderboard";
import { openTested } from "../leaderboard/tested";
import { nameOfTeam, rateOf } from "../leaderboard/words";
import { Bar } from "../site/bar";
import { loadFacts } from "../site/load";
import { LoadingPart } from "../site/loading";
import { linkTo } from "../site/now";
import { Sign } from "../site/ui";
import { capital, clock, whyOf } from "../site/words";
import { askLastFinals } from "../tournament/calls";
import { linkToRace, type Finals } from "../tournament/tournament";
import { NAME_OF } from "../tournament/week";
import { nameOf as nameOfFinalist } from "../tournament/words";
import { askFilms, dropThisFilm } from "./calls";
import { mayOpenKept, pageOf, type FilmInList } from "./film";
import { linkToFilm } from "./link";

export function Front() {
  return (
    <>
      <Bar at="cinema" />
      <main className="films">
        <header>
          <h1>Fight cinema</h1>
          <p className="quiet">
            Watch a simulated run in 3D, on the real ground of its map. Your computer plays the run and draws it. To see your own team, turn on "Record in 3D" beside Simulate in the{" "}
            <a href="/build-editor">build editor</a>, and press "Watch in 3D" under the result.
          </p>
        </header>
        <Tournament />
        <Missions />
        {mayOpenKept(me().user) && <Kept />}
      </main>
    </>
  );
}

/** The newest games of the weekly tournament. Who has won is not here, so that nobody reads it by accident. */
function Tournament() {
  const [finals, setFinals] = useState<Finals | null>(null);
  useEffect(() => void askLastFinals().then(setFinals, console.error), []);
  if (!finals) return null;
  const { week, duels } = finals;
  const last = duels.at(-1)!.round;
  return (
    <section aria-label="Weekly tournament">
      <h2>{last === 2 ? "The final of the weekly tournament" : `${NAME_OF[last]} of the weekly tournament`}</h2>
      <ul>
        {duels
          .filter((it) => it.round === last)
          .map(({ round, number, one, other }) => (
            <li key={number} className="pane">
              <a href={linkToRace({ week, round, duel: number, game: 0 })}>
                <Sign of="swords" size={22} />
                <span>
                  <b>{nameOfFinalist(one!)}</b>
                  <span className="quiet">against</span>
                  <b>{nameOfFinalist(other!)}</b>
                </span>
              </a>
            </li>
          ))}
      </ul>
      <p className="quiet">
        Both teams play beside each other. <a href={linkTo("tournament", week)}>The whole tournament</a>
      </p>
    </section>
  );
}

async function readMissions(): Promise<{ game: Game; rows: PlaceRow[] }> {
  const [facts, rows] = await Promise.all([loadFacts(), askPlaces()]);
  return { game: new Game(facts), rows };
}

function Missions() {
  const [read, setRead] = useState<Awaited<ReturnType<typeof readMissions>> | null>(null);
  const [failed, setFailed] = useState("");
  /** The one that is just opened. */
  const [chosen, choose] = useState<Placed | null>(null);
  useEffect(() => void readMissions().then(setRead, (error: unknown) => setFailed(whyOf(error))), []);
  const watch = async (game: Game, best: Placed, place: Place) => {
    const team = await openTested(game, best, place);
    if (!team) throw new Error("This team is not there any more.");
    location.assign(await linkToFilm(game, team, 1));
  };
  const missions = (read?.game.facts.maps ?? [])
    .filter((it) => it.isMission)
    .map(({ id, name }) => ({ id, name, all: MODES.flatMap((mode) => read?.rows.find((it) => it.map === id && !it.farm && it.mode === mode && it.best) ?? []) }))
    .filter((it) => it.all.length > 0);
  return (
    <section aria-label="Missions">
      <h2>The best team of each mission</h2>
      {failed && <p className="wrong">{failed}</p>}
      {!read && !failed && <LoadingPart what="Looking for the best teams" />}
      {read && missions.length === 0 && <p className="empty">No mission has a best team yet. Watch your own team from the build editor.</p>}
      <ul>
        {missions.map(({ id, name, all }) => (
          <li key={id} className="pane">
            <b>{name}</b>
            {all.map((row) => (
              <button
                key={row.mode}
                type="button"
                disabled={chosen !== null}
                onClick={() => {
                  choose(row.best);
                  setFailed("");
                  watch(read!.game, row.best!, row).catch((error: unknown) => {
                    choose(null);
                    setFailed(whyOf(error));
                  });
                }}
              >
                <Sign of="play" size={16} />
                <span>
                  {`${capital(row.mode)} mode, wins ${Math.round(100 * rateOf(row.best!.result))}%`}
                  <small>{chosen === row.best ? "Opening" : nameOfTeam(row.best!)}</small>
                </span>
              </button>
            ))}
          </li>
        ))}
      </ul>
    </section>
  );
}

/** From the time when only admins could make films, and the server kept them. */
function Kept() {
  const { answer, failed, again } = useAnswer(() => askFilms());
  const [wrong, setWrong] = useState("");
  const drop = (it: FilmInList) => {
    if (!confirm(`Delete the film of ${it.name}? Its link will not work any more.`)) return;
    setWrong("");
    dropThisFilm({ data: { id: it.id } }).then(again, (error: unknown) => setWrong(whyOf(error)));
  };
  if (!failed && !wrong && !answer?.length) return null;
  return (
    <section aria-label="On the server">
      <h2>Older films on the server</h2>
      <p className="quiet">Only admins see these. New films are not kept here any more, because everybody's own computer plays them.</p>
      {(failed || wrong) && <p className="wrong">{failed || wrong}</p>}
      <ul>
        {answer?.map((it) => (
          <li key={it.id} className="pane">
            <a href={pageOf(it.id)}>
              <Sign of="play" size={22} />
              <span>
                <b>{it.name}</b>
                <span className="quiet">
                  {it.team}, {it.mode} mode
                </span>
              </span>
            </a>
            <p>
              <span className={it.isSuccess ? "good" : "bad"}>{it.end}</span>
              <span className="number">{clock(it.seconds)}</span>
            </p>
            <p className="quiet">
              <span>
                {it.by}, {new Date(it.madeAt).toLocaleDateString("en-US", { month: "short", day: "numeric", year: "numeric" })}
              </span>
              <button type="button" className="ghost danger" onClick={() => drop(it)}>
                Delete
              </button>
            </p>
          </li>
        ))}
      </ul>
    </section>
  );
}
