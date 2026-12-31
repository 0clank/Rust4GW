// The guided tours of the missions: /tours has all of them, and /tours/zen-daijun is the film of one.

import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { useEffect, useMemo, useRef, useState } from "react";
import { useOutline } from "../database/details";
import { stepOf } from "../database/words";
import type { Opened } from "../deep/use";
import { Bar } from "../site/bar";
import { around, Board, type Area, type Crowd } from "../site/board";
import { loadTour, loadTours } from "../site/load";
import { LoadingPart, LoadingScreen } from "../site/loading";
import { openedTool } from "../site/needs";
import { linkTo } from "../site/now";
import { Sign } from "../site/ui";
import { count, whyOf } from "../site/words";
import { FilmBar, FilmMarks, KINDS, useFlight } from "./film";
import { usePilot, type Pilot } from "./pilot";
import type { Known, Named, Times, Tour, TourLeg, TourRow } from "./tour";

export function ToursPage({ slug }: { slug: string | null }) {
  const [rows, setRows] = useState<TourRow[] | null>(null);
  const [tour, setTour] = useState<Tour | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => {
    const fail = (error: unknown) => setFailed(whyOf(error));
    loadTours().then(setRows, fail);
    if (slug !== null) loadTour(slug).then(setTour, fail);
  }, []);
  if (slug === null) {
    return (
      <>
        <Bar at="tours" />
        {rows ? <All rows={rows} /> : <LoadingScreen of={openedTool("tours")} failed={failed} />}
      </>
    );
  }
  const isMissing = rows !== null && rows.every((it) => it.slug !== slug);
  return (
    <div className="tour-page">
      <Bar at="tours" />
      {isMissing ? (
        <p className="starting">
          There is no mission like that. <a href={linkTo("tours", null)}>See all missions</a>
        </p>
      ) : tour ? (
        <OneTour tour={tour} next={nextOf(rows, slug)} />
      ) : failed ? (
        <p className="starting wrong">The tour could not be loaded. {failed}</p>
      ) : (
        <LoadingPart what="Loading the tour" isBig />
      )}
    </div>
  );
}

/** The next mission of the same campaign that has a film. */
function nextOf(rows: readonly TourRow[] | null, slug: string): TourRow | null {
  const at = rows?.findIndex((it) => it.slug === slug) ?? -1;
  const own = rows?.[at];
  return (own && rows.slice(at + 1).find((it) => it.campaign === own.campaign && hasFilm(it.known))) ?? null;
}

const hasFilm = (known: Known) => known === "all" || known === "way";

const LEVELS: { known: Known; name: string; about: string }[] = [
  { known: "all", name: "Full tour", about: "The way with its doors and bosses, and what to look out for." },
  { known: "way", name: "The way", about: "How our bot walks through the mission, and what it does at each place." },
  { known: "land", name: "Only the map", about: "Nobody has recorded a way yet. You can look around in 3D, and see the bosses that we know." },
  { known: "nothing", name: "Nothing yet", about: "Only what the wiki says about it." },
];

function has({ known, stops, bosses }: TourRow): string {
  const all = [...(stops > 0 ? [count(stops, "stop")] : []), ...(bosses > 0 ? [`${bosses} known ${bosses === 1 ? "boss" : "bosses"}`] : [])];
  return all.length > 0 ? all.join(", ") : known === "land" ? "no bosses known" : "No map, no way";
}

function All({ rows }: { rows: readonly TourRow[] }) {
  return (
    <main className="tours">
      <header>
        <h1>Mission tours</h1>
        <p>A short 3D film for each mission. The camera flies along the way, and stops at every place that you should know before you play it.</p>
        <dl>
          {LEVELS.map(({ known, name, about }) => {
            const own = rows.filter((it) => it.known === known).length;
            return (
              own > 0 && (
                <div key={known} className={`is-${known}`}>
                  <dt>
                    {name} <span className="number">{own}</span>
                  </dt>
                  <dd>{about}</dd>
                </div>
              )
            );
          })}
        </dl>
      </header>
      {[...Map.groupBy(rows, (it) => it.campaign)].map(([campaign, own]) => (
        <section key={campaign} className="pane">
          <div className="head">
            <h2>{campaign}</h2>
          </div>
          <ol>
            {own.map((it) => (
              <li key={it.slug}>
                <a href={linkTo("tours", it.slug)} className={`is-${it.known}`}>
                  <Sign of={hasFilm(it.known) ? "play" : it.known === "land" ? "map" : "quest"} size={18} />
                  <span>
                    <b>{it.name}</b>
                    <small>
                      {LEVELS.find((level) => level.known === it.known)!.name}
                      {it.known !== "nothing" && `: ${has(it)}`}
                    </small>
                  </span>
                </a>
              </li>
            ))}
          </ol>
        </section>
      ))}
    </main>
  );
}

const NO_LEG: TourLeg = { map: 0, region: null, lines: [], stops: [], bosses: [] };
/** So much of the map is seen around a way whose ground nobody has recorded. */
const BESIDE = 2_000;

function areaOf({ lines, bosses }: TourLeg): Area | null {
  const all = [...lines.flat(), ...bosses.map((it) => it.at)];
  return around(all.map(([x, y]) => ({ west: x - BESIDE, east: x + BESIDE, south: y - BESIDE, north: y + BESIDE })));
}

const crowdsOf = ({ bosses }: TourLeg): Crowd[] => bosses.map(({ at, profession }) => ({ at: [at], profession, boss: true }));

function OneTour({ tour, next }: { tour: Tour; next: TourRow | null }) {
  const [at, setAt] = useState(0);
  const [view, setView] = useState<Opened | null>(null);
  const leg = tour.legs[at] ?? NO_LEG;
  const pilot = useFlight(view, "tour", leg.lines, leg.stops);
  useEffect(() => {
    document.title = `${tour.name}, tour - Rust4GW`;
  }, []);
  useEffect(() => {
    if (pilot && !matchMedia("(prefers-reduced-motion: reduce)").matches) pilot.toggle();
  }, [pilot]);
  const more = tour.legs.length - 1 - at;
  return (
    <main className="tour">
      {tour.legs.length > 0 ? (
        <Stage key={at} tour={tour} leg={leg} pilot={pilot} setView={setView} next={next} go={more > 0 ? () => (setView(null), setAt(at + 1)) : null} />
      ) : (
        <p className="tour-empty quiet">We have neither the map nor a way of this mission yet.</p>
      )}
      <About tour={tour} leg={leg} pilot={pilot} hasView={view !== null} />
    </main>
  );
}

function Stage({ tour, leg, pilot, setView, next, go }: { tour: Tour; leg: TourLeg; pilot: Pilot | null; setView: (view: Opened | null) => void; next: TourRow | null; go: (() => void) | null }) {
  const outline = useOutline(leg.map);
  const area = useMemo(() => outline ?? areaOf(leg), [outline]);
  const ground = useMemo(() => outline && <path className="ground" d={outline.path} />, [outline]);
  const crowds = useMemo(() => crowdsOf(leg), [leg]);
  usePilot(pilot);
  if (!area) return <LoadingPart what="Loading the map" isBig />;
  const { flight, playback, isTaken } = pilot ?? {};
  const isDone = playback !== undefined && playback.now >= playback.end;
  return (
    <Board
      label={`${tour.name} in 3D`}
      area={area}
      ground={ground}
      land={{ map: leg.map, within: outline ? [outline.path] : undefined }}
      isDeep
      crowds={crowds}
      doors={flight?.doors(playback!.now)}
      opened={setView}
      marks={(place) => <FilmMarks place={place} lines={flight?.lines ?? leg.lines} stops={leg.stops} bosses={leg.bosses} from={flight && !isTaken ? flight.placeAt(playback!.now) : null} />}
    >
      <h1 className="tour-name">{tour.name}</h1>
      {pilot && <FilmBar pilot={pilot} />}
      {pilot && isDone && (
        <div className="tour-end">
          <h2>{go ? "The mission goes on" : "That was the whole way"}</h2>
          <p>
            {go ? (
              <button type="button" className="act" onClick={go}>
                Go on to the next map
              </button>
            ) : (
              next && (
                <a className="button is-main" href={linkTo("tours", next.slug)}>
                  Next: {next.name}
                </a>
              )
            )}
            <button type="button" onClick={() => pilot.toggle()}>
              Watch again
            </button>
          </p>
        </div>
      )}
    </Board>
  );
}

const SOURCES: Record<Known, string> = {
  all: "What to do is from the Guild Wars wiki, and the way from missions that we have recorded.",
  way: "This is how our bot walks through the mission. Nobody has written down yet what to look out for.",
  land: "Nobody has recorded a way through this mission yet, so there is no film. Look around on its map.",
  nothing: "Nobody has recorded this mission yet. This is what the wiki says about it.",
};

const under = ({ master, expert }: Times) => `under ${wordsFor(master)}, Expert under ${wordsFor(expert)}`;
const wordsFor = (minutes: number) => (minutes % 1 === 0 ? `${minutes} minutes` : `${Math.floor(minutes)}:${String(Math.round((minutes % 1) * 60)).padStart(2, "0")} minutes`);

/** The same in words: everything that the film stops at, what the wiki tells, and where to read more. */
function About({ tour, leg, pilot, hasView }: { tour: Tour; leg: TourLeg; pilot: Pilot | null; hasView: boolean }) {
  usePilot(pilot);
  const { party, times, tasks, source, known } = tour;
  const halts = pilot?.flight.halts.filter((it) => !it.isBrief) ?? [];
  const now = pilot?.playback.now ?? 0;
  // A bit earlier it already turns there, and its words are there
  const told = pilot?.flight.told(now);
  const here = told && !told.isBrief ? halts.indexOf(told) : halts.findLastIndex((it) => now >= it.from);
  const list = useRef<HTMLOListElement>(null);
  useEffect(() => {
    // Only the pane moves. `scrollIntoView` would move the page as well
    const [box, own] = [list.current?.closest("aside"), list.current?.children[here]];
    if (!(own instanceof HTMLElement) || !box) return;
    const [top, bottom] = [own.offsetTop, own.offsetTop + own.offsetHeight];
    if (top < box.scrollTop || bottom > box.scrollTop + box.clientHeight) box.scrollTop = top - 60;
  }, [here]);
  const stops = leg.stops.filter((it) => !it.isBrief);
  const names = [...Map.groupBy(leg.bosses, (it: Named) => it.name)];
  return (
    <aside className="pane tour-about">
      <p>{SOURCES[known]}</p>
      {(party || times) && (
        <dl className="facts">
          {party && (
            <div>
              <dt>Party</dt>
              <dd>{party}, heroes included</dd>
            </div>
          )}
          {times && (
            <div>
              <dt>Master</dt>
              <dd>{under(times.normal)}</dd>
            </div>
          )}
          {times?.hard && (
            <div>
              <dt>In hard mode</dt>
              <dd>{under(times.hard)}</dd>
            </div>
          )}
        </dl>
      )}
      {stops.length > 0 && (
        <>
          <h2>On the way</h2>
          <ol className="tour-stops" ref={list}>
            {stops.map(({ is, title, text }, at) => {
              const halt = halts[at];
              const words = (
                <>
                  <i>{at + 1}</i>
                  <span>
                    <b>{title}</b>
                    {text && <small>{text}</small>}
                  </span>
                  <Sign of={KINDS[is].sign} size={15} />
                </>
              );
              return (
                <li key={at} className={`is-${is}`} aria-current={at === here ? "step" : undefined}>
                  {pilot && halt ? (
                    <button type="button" className="bare" onClick={() => pilot.go(halt.from)} title="Go there on the map">
                      {words}
                    </button>
                  ) : (
                    <div>{words}</div>
                  )}
                </li>
              );
            })}
          </ol>
          {!hasView && <p className="quiet">The film is part of the map in 3D: the button "3D" on the map opens it.</p>}
        </>
      )}
      {names.length > 0 && (
        <>
          <h2>Known bosses</h2>
          <ul className="tour-bosses">
            {names.map(([name, all]) => (
              <li key={name}>
                {name}
                {all[0]!.onlyIf && <small>{all[0]!.onlyIf}</small>}
              </li>
            ))}
          </ul>
        </>
      )}
      {tasks.length > 0 && (
        <>
          <h2>What the mission asks for</h2>
          <ol className="todo">
            {tasks.map(stepOf).map(({ text, mark }, at) => (
              <li key={at}>
                {mark && <b>{mark}: </b>}
                {text}
              </li>
            ))}
          </ol>
        </>
      )}
      <p className="tour-links">
        <a className="button" href={linkTo("campaign", tour.slug)}>
          Step in the campaign
        </a>
        {source && (
          <a className="button" href={source} target="_blank" rel="noreferrer">
            Wiki
          </a>
        )}
      </p>
    </aside>
  );
}
