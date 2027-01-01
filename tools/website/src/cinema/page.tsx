// Fight cinema: the front page, or one film. A film is a run that this browser plays, or one that it has played before.

import "../site/look.css";
import "../site/lists.css";
import "../account/style.css";
import "./style.css";
import { useEffect, useState } from "react";
import { me } from "../account/me";
import { linkTo } from "../build-editor/link";
import { Game } from "../build-editor/numbers";
import { clock, type Line } from "../build-editor/runs";
import { Bar } from "../site/bar";
import { loadFacts } from "../site/load";
import { LoadingPart } from "../site/loading";
import { remember } from "../site/now";
import { whyOf } from "../site/words";
import { readRaceLink } from "../tournament/tournament";
import { fileOf, mayOpenKept, stageOf, type Film, type Stage } from "./film";
import { Front } from "./front";
import type { Land } from "./land";
import { isSameRun, linkToFilm, readFilmLink } from "./link";
import { keepFilm, keptFilm, playFilm, playFilmOf } from "./play";
import { Player } from "./player";
import { RacePage } from "./race";
import { loadLands } from "./show";

export function CinemaPage({ id }: { id: string | undefined }) {
  // Another link in the same tab only changes this part of the address
  const [hash, setHash] = useState(() => location.hash);
  useEffect(() => {
    const hear = () => setHash(location.hash);
    addEventListener("hashchange", hear);
    return () => removeEventListener("hashchange", hear);
  }, []);
  if (id) return mayOpenKept(me().user) ? <Screening key={id} bring={() => openKept(id)} /> : <OnlyAdmins />;
  const race = readRaceLink(hash);
  if (race) return <RacePage key={hash} which={race} landsOf={landsOf} />;
  return hash.startsWith("#team=") ? <Screening key={hash} bring={(hear, signal) => openLink(`/cinema${hash}`, hear, signal)} /> : <Front />;
}

const OnlyAdmins = () => (
  <>
    <Bar at="cinema" />
    <main className="account">
      <section className="pane">
        <div className="head">
          <h1>Fight cinema</h1>
        </div>
        <p className="card-text">This is one of the first films, and only admins can open it. All others are for everybody.</p>
        <div className="card-buttons">
          <a className="button is-main" href="/cinema">
            To the cinema
          </a>
        </div>
      </section>
    </main>
  </>
);

interface Ready {
  game: Game;
  film: Film;
  lands: ReadonlyMap<number, Land>;
  note?: string;
  contest?: string | null;
}

async function ask<T>(address: string): Promise<T> {
  const answer = await fetch(address);
  if (answer.ok) return (await answer.json()) as T;
  const said = (await answer.json().catch(() => ({}))) as { error?: string };
  throw new Error(said.error ?? `The server did not send it (${answer.status}).`);
}
const landsOf = (film: Film) => loadLands(film, (map) => ask<Stage>(stageOf(map)));

async function openKept(id: string): Promise<Ready> {
  const [facts, film] = await Promise.all([loadFacts(), ask<Film>(fileOf(id))]);
  return { game: new Game(facts), film, lands: await landsOf(film) };
}

async function openLink(link: string, hear: (line: Line) => void, signal: AbortSignal): Promise<Ready> {
  const game = new Game(await loadFacts());
  const wanted = await readFilmLink(game, link.slice(link.indexOf("#")));
  const before = await keptFilm(link);
  if (before) return { game, film: before, lands: await landsOf(before), contest: wanted && wanted !== "broken" ? wanted.contest : null };
  if (!wanted || wanted === "broken") throw new Error("The link does not hold a run that can be played.");
  const { team, seed, contest } = wanted;
  const film = contest === null ? await playFilm(game, team, seed, hear, signal) : await playFilmOf(game, contest, team, seed, hear, signal);
  // Now it is known how long the run takes, and whoever gets the link from here can see whether it is still the same one
  const own = await linkToFilm(game, film.team, seed, film.run, contest);
  signal.throwIfAborted();
  history.replaceState(null, "", own);
  void keepFilm(own, film);
  const note = isSameRun(wanted, film.run) ? undefined : "The simulation has changed since this link was made, so this is not the same run any more.";
  return { game, film, lands: await landsOf(film), contest, ...(note ? { note } : {}) };
}

function Screening({ bring }: { bring: (hear: (line: Line) => void, signal: AbortSignal) => Promise<Ready> }) {
  const [ready, setReady] = useState<Ready | null>(null);
  const [failed, setFailed] = useState("");
  const [heard, hear] = useState<Line | null>(null);
  useEffect(() => {
    const stop = new AbortController();
    const { signal } = stop;
    bring((line) => void (signal.aborted || hear(line)), signal).then(
      (it) => {
        if (signal.aborted) return;
        const { film } = it;
        document.title = `${film.name} - Fight cinema - Rust4GW`;
        remember({ tool: "cinema", title: film.name, note: `film, ${film.team.name}`, link: location.pathname + location.hash });
        setReady(it);
      },
      (error: unknown) => void (signal.aborted || setFailed(whyOf(error))),
    );
    return () => stop.abort();
  }, []);
  return (
    <div className="cinema-page">
      <Bar at="cinema" />
      {ready ? (
        <Player {...ready} close={() => location.assign("/cinema")} more={<More {...ready} />} />
      ) : (
        <main className="cinema is-loading">
          {failed ? (
            <div>
              <p className="wrong">{failed}</p>
              <a href="/cinema">Fight cinema</a>
            </div>
          ) : (
            <Playing line={heard} />
          )}
        </main>
      )}
    </div>
  );
}

/** What the browser does until the film can begin. */
function Playing({ line }: { line: Line | null }) {
  if (line?.is === "loading") return <LoadingPart what="Getting the simulation ready. The first time it downloads about 8 MB" isBig />;
  if (line?.is !== "progress") return <LoadingPart what="Setting the stage" isBig />;
  const { seconds, killed, left } = line;
  return (
    <div className="plays" role="status">
      <h1>Playing the run in your browser</h1>
      <progress max={Math.max(1, killed + left)} value={killed} aria-label="Foes killed" />
      <p className="quiet number">
        {killed} of {killed + left} foes after {clock(seconds * 1_000)}
      </p>
    </div>
  );
}

/** What one can do when the film is over. */
function More({ game, film: { team, run }, contest = null }: Ready) {
  const [failed, setFailed] = useState("");
  const go = (to: Promise<string>) => void to.then((it) => location.assign(it), (error: unknown) => setFailed(whyOf(error)));
  return (
    <>
      <button type="button" onClick={() => go(linkToFilm(game, team, run.seed + 1, undefined, contest))}>
        Play another run
      </button>
      <button type="button" onClick={() => go(linkTo(game, { team, simulation: null }).then((it) => `/build-editor${it}`))}>
        Open this team
      </button>
      {failed && <span className="wrong">{failed}</span>}
    </>
  );
}
