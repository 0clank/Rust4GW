// The best teams overall, whatever the map: /leaderboard

import { useEffect, useState, type ReactNode } from "react";
import type { Game } from "../build-editor/numbers";
import { MODES, type Mode } from "../build-editor/team";
import type { Tally } from "../comments/comments";
import { CommentsOn, useTallies, Worked } from "../comments/said";
import { Classes } from "../measured/maps";
import { Bar } from "../site/bar";
import type { MapOf } from "../site/data";
import { LoadingPart } from "../site/loading";
import { linkTo, readNow, setAddress, setNow } from "../site/now";
import { capital, clock, count } from "../site/words";
import { askOverall } from "./calls";
import { Help } from "./help";
import type { Place } from "./leaderboard";
import { leastMaps, SIZES, type Field, type OnMap, type Overall, type OverallBoard, type Ranked, type Size } from "./overall";
import { Opened } from "./opened";
import { Share, Ways } from "./places";
import { linkToMissions, linkToPlace, nameOfPlace, nameOfTeam, saidOf, tenths } from "./words";

/** Lines before "Show all". */
const SHOWN = 20;

/** Which of the lists is open, and which team in it. */
interface Listed {
  list: Overall;
  choose: (next: Partial<Overall>) => void;
  team: string | null;
  open: (id: string | null) => void;
}

/** The address says it too. `sizes` are those that one can choose. */
export function useListed(on: Field, sizes: readonly Size[]): Listed {
  const [list, setList] = useState((): Overall => {
    const address = new URLSearchParams(location.search);
    return { on, size: sizes.find((it) => `${it}` === address.get("size")) ?? sizes[0] ?? SIZES[0], mode: MODES.find((it) => it === address.get("mode")) ?? readNow().mode };
  });
  const [team, setTeam] = useState(() => new URLSearchParams(location.search).get("team"));
  const choose = (next: Partial<Overall>) => {
    const to = { ...list, ...next };
    setList(to);
    setTeam(null);
    setNow({ mode: to.mode });
    setAddress({ size: `${to.size}`, mode: to.mode, team: null });
  };
  const open = (id: string | null) => {
    setTeam(id);
    setAddress({ team: id });
  };
  return { list, choose, team, open };
}

const Toggles = <T extends string | number>({ name, all, now, choose, words }: { name: string; all: readonly T[]; now: T; choose: (it: T) => void; words: (it: T) => string }) => (
  <div className="toggles" role="group" aria-label={name}>
    {all.map((it) => (
      <button key={it} type="button" aria-pressed={it === now} onClick={() => choose(it)}>
        {words(it)}
      </button>
    ))}
  </div>
);
export const ModeToggles = ({ list: { mode }, choose }: Listed) => <Toggles name="Mode" all={MODES} now={mode} choose={(mode) => choose({ mode })} words={capital} />;
export const SizeToggles = ({ list: { size }, choose, sizes }: Listed & { sizes: readonly Size[] }) => <Toggles name="How many people" all={sizes} now={size} choose={(size) => choose({ size })} words={(it) => `${it} people`} />;

/** The teams of one list, the best one first. `before` stands above them. */
export function Ranking({ title, listed, game, maps, before }: { title: ReactNode; listed: Listed; game: Game; maps: readonly MapOf[]; before: ReactNode }) {
  const { list, team, open } = listed;
  const { on, size, mode } = list;
  const [board, setBoard] = useState<OverallBoard | null>(null);
  const [failed, setFailed] = useState("");
  const [isAll, showAll] = useState(false);
  useEffect(() => {
    let isOld = false;
    setBoard(null);
    setFailed("");
    askOverall({ data: list }).then(
      (it) => void (isOld || setBoard(it)),
      (error: unknown) => void (isOld || setFailed(error instanceof Error ? error.message : String(error))),
    );
    return () => void (isOld = true);
  }, [on, size, mode]);
  const [last] = useState(() => readNow().map);
  const [tallies, countAgain] = useTallies(null);
  const ranked = board?.ranked ?? [];
  /** Only once somebody has said something. */
  const hasGame = ranked.some((it) => tallies[it.id]);
  const own = maps.find((it) => it.slug === last)?.id;
  const openAt = board?.maps.find((it) => it === own) ?? board?.maps[0];
  const [one, wins] = WORDS[on];
  return (
    <section className="pane" aria-label="Teams">
      <div className="head">
        {title}
        {board && board.maps.length > 0 && <small>{`You with ${size - 1} heroes, ${on === "missions" ? "in" : "on"} ${count(board.maps.length, one)}`}</small>}
      </div>
      {before}
      {ranked.length > 0 && (
        <div className="scrolls-x">
          <table>
            <thead>
              <tr>
                <th />
                <th>Team</th>
                <th>Points</th>
                <th className="on-pc">{wins}</th>
                {hasGame && <th className="on-pc">In the game</th>}
                <th className="number on-pc">Time</th>
                <th className="number on-pc">Deaths</th>
              </tr>
            </thead>
            <tbody>
              {(isAll ? ranked : ranked.slice(0, SHOWN)).map((it, at) => (
                <TeamLine key={it.id} of={it} rank={at + 1} isOpen={it.id === team} open={open} game={game} maps={maps} list={list} all={board!.maps.length} at={openAt!} said={tallies[it.id]} hasGame={hasGame} countAgain={countAgain} />
              ))}
            </tbody>
          </table>
        </div>
      )}
      {ranked.length > SHOWN && (
        <button type="button" className="plain more" onClick={() => showAll(!isAll)}>
          {isAll ? "Show only the best" : `Show all ${ranked.length}`}
        </button>
      )}
      {board && ranked.length === 0 && (
        <p className="empty">
          No team is on this list yet. A team has to play {on === "missions" ? "in" : "on"} half of the {one}s for {size} people{board.maps.length > 0 && `, which are ${leastMaps(board.maps.length)} at the moment`}. Press "
          {on === "missions" ? "Help in missions" : "Help simulate"}" to add some runs.
        </p>
      )}
      {!board && (failed ? <p className="empty wrong">This list could not be loaded. {failed}</p> : <LoadingPart what="Loading the best teams" isBig />)}
    </section>
  );
}
const WORDS: Record<Field, [one: string, wins: string]> = { maps: ["map", "Clears"], missions: ["mission", "Wins"] };

export function BestTeams({ game, maps }: { game: Game; maps: readonly MapOf[] }) {
  const listed = useListed("maps", SIZES);
  const { list, choose } = listed;
  const [before] = useState(() => readNow().map);
  // Another map in the bar is a question about that map
  const go = (map: MapOf | null, next: Mode) => (map && map.slug !== before ? location.assign(linkTo("leaderboard", map.slug, { mode: next })) : choose({ mode: next }));
  return (
    <>
      <Bar at="leaderboard" choose={go} />
      <main className="leaderboard">
        <div className="main">
          <Ways at="best" mode={list.mode} />
          <Ranking
            title={<h1>Best teams overall</h1>}
            listed={listed}
            game={game}
            maps={maps}
            before={
              <div className="choices">
                <SizeToggles {...listed} sizes={SIZES} />
                <ModeToggles {...listed} />
              </div>
            }
          />
        </div>
        <aside>
          <section className="pane" aria-label="How the points work">
            <div className="head">
              <h2>How the points work</h2>
            </div>
            <ul className="rules">
              <li>On each map, the best team has 100 points. Whoever needs twice as long has 50.</li>
              <li>A death counts as one more minute. A run that fails counts as 30 more minutes, and 30 seconds for each foe that is left.</li>
              <li>The points here are the average of all maps for {list.size} people. If a team has not played on one of them yet, its worst map counts for that one.</li>
              <li>Each team plays with the build for you that is shown with it. It counts as much as the heroes.</li>
              <li>
                Missions have <a href={linkToMissions(list.mode)}>their own list</a>, and farms do not count.
              </li>
            </ul>
          </section>
          <Help game={game} maps={maps} at={null} />
        </aside>
      </main>
    </>
  );
}

interface Line {
  of: Ranked;
  rank: number;
  isOpen: boolean;
  open: (id: string | null) => void;
  game: Game;
  maps: readonly MapOf[];
  list: Overall;
  all: number;
  at: number;
  /** What players say who have played it in the game, on any map. */
  said: Tally | undefined;
  /** Whether the table has a column for that. */
  hasGame: boolean;
  countAgain: () => void;
}
function TeamLine({ of, rank, isOpen, open, game, maps, list, all, at, said, hasGame, countAgain }: Line) {
  const { id, members, points, result, on, by, isHelped } = of;
  const [one, wins] = WORDS[list.on];
  const notes = [...(isHelped ? ["with consumables"] : []), ...(on.length < all ? [`${on.length} of ${all} ${one}s`] : [])];
  return (
    <>
      <tr className={isOpen ? "is-open" : undefined} onClick={() => open(isOpen ? null : id)}>
        <td className="number quiet">{rank}</td>
        <td className="team">
          <button type="button" className="bare" aria-expanded={isOpen}>
            <Classes of={members.map((it) => it.profession)} />
            <span>
              <b>{nameOfTeam(of)}</b>
              {by && <small> by {by}</small>}
              <small className="on-phone">{[`${clears(result)} ${wins.toLowerCase()}`, ...(result.seconds ? [clock(result.seconds)] : []), `${tenths(result.deaths)} deaths`, ...saidOf(said)].join(", ")}</small>
              {notes.length > 0 && <small> {notes.join(", ")}</small>}
            </span>
          </button>
        </td>
        <td>
          <Points of={points} />
        </td>
        <td className="on-pc">{clears(result)}</td>
        {hasGame && (
          <td className="on-pc">
            <Worked of={said} />
          </td>
        )}
        <td className="number on-pc">{result.seconds && clock(result.seconds)}</td>
        <td className="number on-pc">{tenths(result.deaths)}</td>
      </tr>
      {isOpen && (
        <tr className="opened">
          <td colSpan={hasGame ? 7 : 6}>
            <Opened of={of} game={game} place={{ map: at, farm: null, mode: list.mode }}>
              <OnMaps on={on} maps={maps} list={list} />
              <CommentsOn about={{ team: id, at: null }} places={placesOf(on, at, list.mode)} maps={maps} changed={countAgain} />
            </Opened>
          </td>
        </tr>
      )}
    </>
  );
}

/** Where somebody can have played it, the open map first. */
function placesOf(on: readonly OnMap[], at: number, mode: Mode): [Place, ...Place[]] {
  const placeOn = (map: number): Place => ({ map, farm: null, mode });
  return [placeOn(at), ...on.filter((it) => it.map !== at).map((it) => placeOn(it.map))];
}

const clears = ({ cleared, runs }: { cleared: number; runs: number }) => `${Math.round((100 * cleared) / Math.max(1, runs))}%`;

const Points = ({ of }: { of: number }) => (
  <span className="rate-of">
    <span className={of >= 75 ? "bar" : "bar is-fair"} style={{ "--part": `${of}%` }} />
    {of.toFixed(1)}
  </span>
);

/** Where the team is good, and where it is not. */
function OnMaps({ on, maps, list: { on: field, mode } }: { on: readonly OnMap[]; maps: readonly MapOf[]; list: Overall }) {
  const [one, wins] = WORDS[field];
  return (
    <table className="on-maps">
      <thead>
        <tr>
          <th>{capital(one)}</th>
          <th>Points</th>
          <th>{wins} it</th>
          <th className="number on-pc">Time</th>
          <th className="number on-pc">Deaths</th>
        </tr>
      </thead>
      <tbody>
        {[...on]
          .sort((a, b) => b.points - a.points)
          .map(({ map, points, result }) => {
            const place = { map, farm: null, mode };
            return (
              <tr key={map}>
                <td>
                  <a href={linkToPlace(place, maps)}>{nameOfPlace(place, maps)}</a>
                </td>
                <td>
                  <Points of={points} />
                </td>
                <td>
                  <Share of={{ result }} />
                </td>
                <td className="number on-pc">{result.seconds && clock(result.seconds)}</td>
                <td className="number on-pc">{tenths(result.deaths)}</td>
              </tr>
            );
          })}
      </tbody>
    </table>
  );
}
