// The weekly tournament: /tournament is this week, and /tournament/2027-01-04 any other one.

import "../site/look.css";
import "../site/lists.css";
import "../shared/style.css";
import "./style.css";
import { useEffect, useMemo, useRef, useState } from "react";
import { Game } from "../build-editor/numbers";
import { wordsOf } from "../contest/rules";
import { useFiles } from "../database/frame";
import { linkToPlace } from "../leaderboard/words";
import { Bar } from "../site/bar";
import { SmallMap, type Crowd } from "../site/board";
import type { MapOf, Outline } from "../site/data";
import { loadFacts, loadGroups, loadOutline } from "../site/load";
import { LoadingScreen } from "../site/loading";
import { openedTool } from "../site/needs";
import { linkTo, nameOfMap, remember } from "../site/now";
import { Sign } from "../site/ui";
import { whyOf } from "../site/words";
import { askTournament } from "./calls";
import { Enter } from "./enter";
import { Finals } from "./finals";
import { Ranking } from "./ranking";
import { hasSeen, seeFinal } from "./seen";
import { contestOf, RULES, RUNS, WINS, type Champion, type Tournament, type TournamentPage as Page } from "./tournament";
import { FINALISTS, isWeek, timesOf, weekAfter, weekOf } from "./week";
import { dateOf, dayOf, momentOf, nameOf, untilWords } from "./words";

const SECOND = 1_000;
/** So often the page asks who has entered meanwhile. */
const ASKS = 120 * SECOND;

export function TournamentPage({ week: wanted }: { week: string | undefined }) {
  const { files, failed } = useFiles("maps");
  const [game, setGame] = useState<Game | null>(null);
  const [page, setPage] = useState<Page | null>(null);
  const [wrong, setWrong] = useState("");
  const [now, setNow] = useState(Date.now);
  const thisWeek = weekOf(now);
  const week = wanted !== undefined && isWeek(wanted) ? wanted : thisWeek;
  const asked = useRef("");
  const read = async () => {
    asked.current = week;
    const found = JSON.parse(await askTournament({ data: { week } })) as Page;
    if (asked.current === week) setPage(found);
  };
  useEffect(() => {
    loadFacts()
      .then((it) => setGame(new Game(it)))
      .catch((error: unknown) => setWrong(whyOf(error)));
    const timer = setInterval(() => setNow(Date.now()), 10 * SECOND);
    return () => clearInterval(timer);
  }, []);
  // Again when something has happened, such as the end of a round
  const { opens, closes, shown, ends } = timesOf(week);
  const step = [opens, closes, shown[8], shown[4], shown[2], ends].filter((it) => it <= now).length;
  useEffect(() => void read().catch((error: unknown) => setWrong(whyOf(error))), [week, step]);
  useEffect(() => {
    const timer = setInterval(() => void (document.hidden || read().catch(console.error)), ASKS);
    return () => clearInterval(timer);
  }, [week]);

  if (!files || !game || !page) {
    return (
      <>
        <Bar at="tournament" />
        <LoadingScreen of={openedTool("tournament")} failed={failed || wrong} />
      </>
    );
  }
  const { maps } = files.maps;
  return (
    <>
      <Bar at="tournament" />
      {page.shown ? <Week key={page.shown.week} game={game} maps={maps} shown={page.shown} champions={page.champions} now={now} again={read} /> : <None week={week} now={now} champions={page.champions} maps={maps} />}
    </>
  );
}

/** Before the first one, or an address of a week without one. */
function None({ week, now, champions, maps }: { week: string; now: number; champions: readonly Champion[]; maps: readonly MapOf[] }) {
  const isThis = week === weekOf(now);
  const next = timesOf(weekAfter(weekOf(now))).opens;
  return (
    <main className="tournament is-alone">
      <header>
        <div>
          <h1>Weekly tournament</h1>
          {isThis ? (
            <p>
              The next one begins on <b>{dateOf(next)}</b>, in {untilWords(next - now)}.
            </p>
          ) : (
            <p>
              There was none in this week. <a href={linkTo("tournament", null)}>To the one of this week</a>
            </p>
          )}
        </div>
      </header>
      <div className="main">
        <How />
        <Champions all={champions} maps={maps} hidden={null} />
      </div>
    </main>
  );
}

interface WeekOf {
  game: Game;
  maps: readonly MapOf[];
  shown: Tournament;
  champions: readonly Champion[];
  now: number;
  again: () => Promise<unknown>;
}
function Week({ game, maps, shown, champions, now, again }: WeekOf) {
  const { week } = shown;
  const times = timesOf(week);
  const contest = useMemo(() => contestOf(shown), [week]);
  const map = maps.find((it) => it.id === shown.map) ?? null;
  const name = map ? nameOfMap(map) : `Map ${shown.map}`;
  const isOpen = now >= times.opens && now < times.closes;
  const isThis = week === weekOf(now);
  // Somebody who comes on Monday has missed nothing by reading how the last one ended
  const [isTold, setTold] = useState(() => !isThis || hasSeen(week));
  const tell = () => {
    seeFinal(week);
    setTold(true);
  };
  const final = shown.duels.find((it) => it.round === 2);
  const isOver = final?.winner != null;
  const champion = isOver ? (final.winner === 1 ? final.one : final.other) : null;
  useEffect(() => {
    document.title = `${name} - Weekly tournament - Rust4GW`;
    remember({ tool: "tournament", title: "Weekly tournament", note: name, link: linkTo("tournament", isThis ? null : week) });
  }, []);
  const next = ([["The quarter-finals are shown", times.shown[8]], ["The semi-finals are shown", times.shown[4]], ["The final is shown", times.shown[2]]] as const).find(([, it]) => now < it);
  return (
    <main className="tournament">
      <header>
        <div>
          <h1>{isThis ? "Weekly tournament" : `Tournament from ${dayOf(times.opens)}`}</h1>
          {isOpen ? (
            <p>
              Enter a team until <b>{momentOf(times.closes)}</b>. That is in {untilWords(times.closes - now)}.
            </p>
          ) : champion && isTold ? (
            <p>
              <b>{nameOf(champion)}</b> by {champion.by} has won.
            </p>
          ) : isOver ? (
            <p>The final is over. Watch it below, before somebody tells you how it ended.</p>
          ) : next ? (
            <p>
              {next[0]} on <b>{momentOf(next[1])}</b>. That is in {untilWords(next[1] - now)}.
            </p>
          ) : (
            <p>{shown.teams.length === 0 ? "Nobody has entered a team." : "The server still plays the last games."}</p>
          )}
        </div>
        <nav aria-label="Other weeks">
          {champions.some((it) => it.week < week) && (
            <a className="button" href={linkTo("tournament", champions.find((it) => it.week < week)!.week)}>
              <Sign of="left" size={14} />
              Week before
            </a>
          )}
          {!isThis && (
            <a className="button" href={linkTo("tournament", null)}>
              This week
            </a>
          )}
        </nav>
      </header>
      <div className="main">
        {!isOpen && <Finals game={game} shown={shown} now={now} isTold={isTold} tell={tell} />}
        {isOpen && <Enter game={game} shown={shown} contest={contest} map={map} maps={maps} again={again} />}
        <Ranking teams={shown.teams} isOpen={isOpen} again={() => void again()} />
      </div>
      <aside>
        <Where map={map} name={name} place={contest} maps={maps} />
        <Steps week={week} now={now} />
        <How />
        <Champions all={champions} maps={maps} hidden={isTold ? null : week} />
      </aside>
    </main>
  );
}

function Where({ map, name, place, maps }: { map: MapOf | null; name: string; place: Parameters<typeof linkToPlace>[0]; maps: readonly MapOf[] }) {
  const [ground, setGround] = useState<Outline | null>(null);
  const [crowds, setCrowds] = useState<Crowd[]>([]);
  useEffect(() => {
    if (!map?.hasGround) return;
    loadOutline(map.id).then(setGround, console.error);
    loadGroups(map.id).then(
      (groups) => setCrowds([{ at: groups.filter((it) => !it.foes.some((foe) => foe.boss)).map(({ x, y }) => [x, y]) }, { at: groups.filter((it) => it.foes.some((foe) => foe.boss)).map(({ x, y }) => [x, y]), kind: "gold", boss: true }]),
      () => {},
    );
  }, []);
  const links: [href: string, text: string][] = map
    ? [
        [linkTo("map-viewer", null, { map: map.slug, mode: place.mode }), "Open the map"],
        [linkToPlace(place, maps), "Best known teams"],
      ]
    : [];
  return (
    <section className="pane where" aria-label="Where it is played">
      <div className="head">
        <h2>{name}</h2>
        <small>{place.mode === "hard" ? "Hard mode" : "Normal mode"}</small>
      </div>
      <div className="ground-of-week">{ground && <SmallMap map={map!.id} ground={ground} crowds={crowds} label={name} />}</div>
      {crowds.length > 0 && <p className="quiet">Red are groups of foes, gold are bosses.</p>}
      <div className="row">
        {links.map(([href, text]) => (
          <a key={text} className="button" href={href}>
            {text}
          </a>
        ))}
      </div>
    </section>
  );
}

/** The days of the week, and where we are. */
function Steps({ week, now }: { week: string; now: number }) {
  const { opens, closes, shown } = timesOf(week);
  const steps = ([["It begins", opens], ["Last moment to enter", closes], ["Quarter-finals", shown[8]], ["Semi-finals", shown[4]], ["Final", shown[2]]] as const).map(([what, at]) => ({ what, at, isOver: at <= now }));
  const next = steps.find((it) => !it.isOver);
  return (
    <section className="pane" aria-label="When">
      <div className="head">
        <h2>When</h2>
        <small>In your time</small>
      </div>
      <ol className="steps">
        {steps.map((it) => (
          <li key={it.what} className={it.isOver ? "is-over" : it === next ? "is-next" : undefined} aria-current={it === next ? "step" : undefined}>
            <span>{it.what}</span>
            <time dateTime={new Date(it.at).toISOString()}>{momentOf(it.at)}</time>
          </li>
        ))}
      </ol>
    </section>
  );
}

const How = () => (
  <section className="pane" aria-label="How it works">
    <div className="head">
      <h2>How it works</h2>
    </div>
    <ul className="how">
      <li>Each week has another map in hard mode, for 8 people. All teams play the same {RUNS} runs there, in the simulation.</li>
      <li>The result is the mean of all runs in minutes. A death costs 1 minute, and a lost run 30 minutes and half a minute for each foe that is left.</li>
      <li>{RULES.map(wordsOf).join(". ")}. Nobody can enter the same skills as somebody else, and your best team counts.</li>
      <li>
        The best {FINALISTS} meet in the finals. Whoever wins {WINS} games goes on, and the luck of these games is drawn only when they are played.
      </li>
      <li>Your own computer plays the runs, and our server plays those that matter again. An invented result is out.</li>
      <li>Nobody sees what is in your team. Only those of the finals are shown once the last day to enter is over.</li>
    </ul>
  </section>
);

function Champions({ all, maps, hidden }: { all: readonly Champion[]; maps: readonly MapOf[]; /** The week of which the page does not say who has won. */ hidden: string | null }) {
  const won = all.filter((it) => it.week !== hidden && it.by !== null);
  if (won.length === 0) return null;
  return (
    <section className="pane" aria-label="Champions">
      <div className="head">
        <h2>Champions</h2>
      </div>
      <ul className="links">
        {won.map(({ week, map, name, by }) => {
          const place = maps.find((it) => it.id === map);
          return (
            <li key={week}>
              <a href={linkTo("tournament", week)}>
                <Sign of="cup" size={18} />
                <span>
                  <b>{nameOf({ name: name ?? "", by: by! })}</b>
                  <small>{`by ${by}, ${place ? nameOfMap(place) : `map ${map}`}`}</small>
                </span>
                <i>{dayOf(timesOf(week).shown[2])}</i>
              </a>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
