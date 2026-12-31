// Fight cinema: the list of all films, or one of them. Only for those whom film.ts allows it, and the server asks as well.

import "../site/look.css";
import "../site/lists.css";
import "../account/style.css";
import "./style.css";
import { useEffect, useState } from "react";
import { me } from "../account/me";
import { useAnswer } from "../admin/page";
import { Game } from "../build-editor/numbers";
import { Bar } from "../site/bar";
import { loadFacts } from "../site/load";
import { LoadingPart } from "../site/loading";
import { Sign } from "../site/ui";
import { clock, whyOf } from "../site/words";
import { askFilms, dropThisFilm } from "./calls";
import { fileOf, mayMake, mayWatch, pageOf, stageOf, type Film, type FilmInList, type Stage } from "./film";
import type { Land } from "./land";
import { Player } from "./player";
import { loadLands } from "./show";

const TITLE = "Fight cinema";

export function CinemaPage({ id }: { id: string | undefined }) {
  const { user } = me();
  if (!mayWatch(user)) return <NotYet isUser={user !== null} />;
  return id ? <OneFilm key={id} id={id} /> : <AllFilms />;
}

const NotYet = ({ isUser }: { isUser: boolean }) => (
  <>
    <Bar />
    <main className="account">
      <section className="pane">
        <div className="head">
          <h1>{TITLE}</h1>
        </div>
        <p className="card-text">Films of simulated fights are only for the admins of this website for now.</p>
        {!isUser && (
          <div className="card-buttons">
            <a className="button is-main" href="/account">
              Sign in
            </a>
          </div>
        )}
      </section>
    </main>
  </>
);

function AllFilms() {
  const { answer, failed, again } = useAnswer(() => askFilms());
  const [wrong, setWrong] = useState("");
  const drop = (it: FilmInList) => {
    if (!confirm(`Delete the film of ${it.name}? Its link will not work any more.`)) return;
    setWrong("");
    dropThisFilm({ data: { id: it.id } }).then(again, (error: unknown) => setWrong(whyOf(error)));
  };
  return (
    <>
      <Bar />
      <main className="films">
        <header>
          <h1>{TITLE}</h1>
          <p className="quiet">
            Watch a simulated run in 3D, on the real ground of its map. To make a film, <a href="/build-editor">play a team</a> and press "Watch in 3D" under its result. Only admins can see this page and the
            films.
          </p>
        </header>
        {(failed || wrong) && <p className="wrong">{failed || wrong}</p>}
        {!answer && !failed && <LoadingPart what="Looking for films" />}
        {answer?.length === 0 && <p className="empty">There is no film yet.</p>}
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
                {mayMake(me().user) && (
                  <button type="button" className="ghost danger" onClick={() => drop(it)}>
                    Delete
                  </button>
                )}
              </p>
            </li>
          ))}
        </ul>
      </main>
    </>
  );
}

interface Ready {
  game: Game;
  film: Film;
  lands: ReadonlyMap<number, Land>;
}

async function ask<T>(address: string): Promise<T> {
  const answer = await fetch(address);
  if (answer.ok) return (await answer.json()) as T;
  const said = (await answer.json().catch(() => ({}))) as { error?: string };
  throw new Error(said.error ?? `The server did not send the film (${answer.status}).`);
}

async function open(id: string): Promise<Ready> {
  const [facts, film] = await Promise.all([loadFacts(), ask<Film>(fileOf(id))]);
  return { game: new Game(facts), film, lands: await loadLands(film, (map) => ask<Stage>(stageOf(map))) };
}

function OneFilm({ id }: { id: string }) {
  const [ready, setReady] = useState<Ready | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => void open(id).then(setReady, (error: unknown) => setFailed(whyOf(error))), [id]);
  return (
    <div className="cinema-page">
      <Bar />
      {ready ? (
        <Player {...ready} close={() => location.assign("/cinema")} />
      ) : (
        <main className="cinema is-loading">
          {failed ? (
            <div>
              <p className="wrong">{failed}</p>
              <a href="/cinema">All films</a>
            </div>
          ) : (
            <LoadingPart what="Setting the stage" isBig />
          )}
        </main>
      )}
    </div>
  );
}
