// The best teams overall, whatever the map: /leaderboard

import { useEffect, useState } from "react";
import type { Game } from "../build-editor/numbers";
import { MODES, type Mode } from "../build-editor/team";
import { Classes } from "../measured/maps";
import { Bar } from "../site/bar";
import type { MapOf } from "../site/data";
import { linkTo, readNow, setAddress, setNow } from "../site/now";
import { capital, clock, count } from "../site/words";
import { askOverall } from "./calls";
import { Help } from "./help";
import { leastMaps, SIZES, type OnMap, type Overall, type OverallBoard, type Ranked } from "./overall";
import { Opened } from "./opened";
import { Share, Ways } from "./places";
import { linkToPlace, nameOfPlace, nameOfTeam, tenths } from "./words";

function wantedList(): Overall {
  const address = new URLSearchParams(location.search);
  return {
    size: SIZES.find((it) => `${it}` === address.get("size")) ?? SIZES[0],
    isBare: address.get("who") === "heroes",
    mode: MODES.find((it) => it === address.get("mode")) ?? readNow().mode,
  };
}

/** Lines before "Show all". */
const SHOWN = 20;

export function BestTeams({ game, maps }: { game: Game; maps: readonly MapOf[] }) {
  const [list, setList] = useState(wantedList);
  const [team, setTeam] = useState(() => new URLSearchParams(location.search).get("team"));
  const [board, setBoard] = useState<OverallBoard | null>(null);
  const [failed, setFailed] = useState("");
  const [isAll, showAll] = useState(false);
  const { size, isBare, mode } = list;
  useEffect(() => {
    let isOld = false;
    setBoard(null);
    setFailed("");
    askOverall({ data: list }).then(
      (it) => void (isOld || setBoard(it)),
      (error: unknown) => void (isOld || setFailed(error instanceof Error ? error.message : String(error))),
    );
    return () => void (isOld = true);
  }, [size, isBare, mode]);
  const choose = (next: Partial<Overall>) => {
    const to = { ...list, ...next };
    setList(to);
    setTeam(null);
    setNow({ mode: to.mode });
    setAddress({ size: `${to.size}`, who: to.isBare ? "heroes" : null, mode: to.mode, team: null });
  };
  const open = (id: string | null) => {
    setTeam(id);
    setAddress({ team: id });
  };
  const [before] = useState(() => readNow().map);
  // Another map in the bar is a question about that map
  const go = (map: MapOf | null, next: Mode) => (map && map.slug !== before ? location.assign(linkTo("leaderboard", map.slug, { mode: next })) : choose({ mode: next }));
  const ranked = board?.ranked ?? [];
  const own = maps.find((it) => it.slug === before)?.id;
  const openAt = board?.maps.find((it) => it === own) ?? board?.maps[0];
  return (
    <>
      <Bar at="leaderboard" choose={go} />
      <main className="leaderboard">
        <div className="main">
          <Ways at="best" mode={mode} />
          <section className="pane" aria-label="Teams">
            <div className="head">
              <h1>Best teams overall</h1>
              {board && board.maps.length > 0 && <small>{`On ${count(board.maps.length, "map")} for ${size} people`}</small>}
            </div>
            <div className="choices">
              <div className="toggles" role="group" aria-label="How many people">
                {SIZES.map((it) => (
                  <button key={it} type="button" aria-pressed={it === size} onClick={() => choose({ size: it })}>
                    {it} people
                  </button>
                ))}
              </div>
              <div className="toggles" role="group" aria-label="Who counts">
                <button type="button" aria-pressed={!isBare} onClick={() => choose({ isBare: false })}>
                  With the player's build
                </button>
                <button type="button" aria-pressed={isBare} onClick={() => choose({ isBare: true })}>
                  Only the heroes
                </button>
              </div>
              <div className="toggles" role="group" aria-label="Mode">
                {MODES.map((it) => (
                  <button key={it} type="button" aria-pressed={it === mode} onClick={() => choose({ mode: it })}>
                    {capital(it)}
                  </button>
                ))}
              </div>
            </div>
            {ranked.length > 0 && (
              <div className="scrolls-x">
                <table>
                  <thead>
                    <tr>
                      <th />
                      <th>Team</th>
                      <th>Points</th>
                      <th className="on-pc">Clears</th>
                      <th className="number on-pc">Time</th>
                      <th className="number on-pc">Deaths</th>
                    </tr>
                  </thead>
                  <tbody>
                    {(isAll ? ranked : ranked.slice(0, SHOWN)).map((it, at) => (
                      <TeamLine key={it.id} of={it} rank={at + 1} isOpen={it.id === team} open={open} game={game} maps={maps} list={list} all={board!.maps.length} at={openAt!} />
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
                No team is on this list yet. A team has to play on half of the maps for {size} people{board.maps.length > 0 && `, which are ${leastMaps(board.maps.length)} at the moment`}. Press "Help simulate" to add some runs.
              </p>
            )}
            {!board && <p className={failed ? "empty wrong" : "empty"}>{failed ? `This list could not be loaded. ${failed}` : "Loading"}</p>}
          </section>
        </div>
        <aside>
          <section className="pane" aria-label="How the points work">
            <div className="head">
              <h2>How the points work</h2>
            </div>
            <ul className="rules">
              <li>On each map, the best team has 100 points. Whoever needs twice as long has 50.</li>
              <li>A death counts as one more minute. A run that fails counts as 30 more minutes, and 30 seconds for each foe that is left.</li>
              <li>The points here are the average of all maps for {size} people. If a team has not played on one of them yet, its worst map counts for that one.</li>
              <li>{isBare ? "The player brings no skills and no gear, which is the same for all teams. So only the heroes make a difference." : "The skills and the gear of the player count as well."}</li>
              <li>Missions and farms do not count.</li>
            </ul>
          </section>
          <Help game={game} maps={maps} at={null} />
        </aside>
      </main>
    </>
  );
}

function TeamLine({ of, rank, isOpen, open, game, maps, list, all, at }: { of: Ranked; rank: number; isOpen: boolean; open: (id: string | null) => void; game: Game; maps: readonly MapOf[]; list: Overall; all: number; at: number }) {
  const { id, points, result, on, by, isHelped } = of;
  const members = list.isBare ? of.members.slice(1) : of.members;
  const notes = [...(isHelped ? ["with consumables"] : []), ...(on.length < all ? [`${on.length} of ${all} maps`] : [])];
  return (
    <>
      <tr className={isOpen ? "is-open" : undefined} onClick={() => open(isOpen ? null : id)}>
        <td className="number quiet">{rank}</td>
        <td className="team">
          <button type="button" className="bare" aria-expanded={isOpen}>
            <Classes of={members.map((it) => it.profession)} />
            <span>
              <b>{nameOfTeam({ ...of, members })}</b>
              {by && <small> by {by}</small>}
              <small className="on-phone">{[`${clears(result)} clears`, ...(result.seconds ? [clock(result.seconds)] : []), `${tenths(result.deaths)} deaths`].join(", ")}</small>
              {notes.length > 0 && <small> {notes.join(", ")}</small>}
            </span>
          </button>
        </td>
        <td>
          <Points of={points} />
        </td>
        <td className="on-pc">{clears(result)}</td>
        <td className="number on-pc">{result.seconds && clock(result.seconds)}</td>
        <td className="number on-pc">{tenths(result.deaths)}</td>
      </tr>
      {isOpen && (
        <tr className="opened">
          <td colSpan={6}>
            <Opened of={of} game={game} place={{ map: at, farm: null, mode: list.mode }}>
              <OnMaps on={on} maps={maps} mode={list.mode} />
            </Opened>
          </td>
        </tr>
      )}
    </>
  );
}

const clears = ({ cleared, runs }: { cleared: number; runs: number }) => `${Math.round((100 * cleared) / Math.max(1, runs))}%`;

const Points = ({ of }: { of: number }) => (
  <span className="rate-of">
    <span className={of >= 75 ? "bar" : "bar is-fair"} style={{ "--part": `${of}%` }} />
    {of.toFixed(1)}
  </span>
);

/** Where the team is good, and where it is not. */
function OnMaps({ on, maps, mode }: { on: readonly OnMap[]; maps: readonly MapOf[]; mode: Mode }) {
  return (
    <table className="on-maps">
      <thead>
        <tr>
          <th>Map</th>
          <th>Points</th>
          <th>Clears it</th>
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
