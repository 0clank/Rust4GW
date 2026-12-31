// The missions, each with its best team, and the best teams over all of them: /leaderboard/missions

import { useEffect, useMemo, useState } from "react";
import type { Game } from "../build-editor/numbers";
import type { Mode } from "../build-editor/team";
import { Classes } from "../measured/maps";
import { loadMissions, type MeasuredMission } from "../measured/measured";
import { Bar } from "../site/bar";
import type { MapOf } from "../site/data";
import { LoadingPart } from "../site/loading";
import { linkTo, readNow } from "../site/now";
import { Sign } from "../site/ui";
import { capital, clock, count } from "../site/words";
import { ModeToggles, Ranking, SizeToggles, useListed } from "./best";
import { askPlaces } from "./calls";
import { Help } from "./help";
import type { Place, PlaceRow } from "./leaderboard";
import { fieldOf, sizeOfPlace, SIZES } from "./overall";
import { Share, Ways } from "./places";
import { linkToPlace, nameOfTeam, rewardFor, tenths } from "./words";

/** One mission says nothing more than its own leaderboard does. */
const LEAST_MISSIONS = 2;

export function MissionsPage({ game, maps }: { game: Game; maps: readonly MapOf[] }) {
  const missions = useMemo(() => game.facts.maps.filter((it) => fieldOf(it) === "missions"), []);
  const sizes = SIZES.filter((size) => missions.filter((it) => sizeOfPlace(it) === size).length >= LEAST_MISSIONS);
  const listed = useListed("missions", sizes);
  const { list, choose } = listed;
  const { mode, size } = list;
  const [rows, setRows] = useState<PlaceRow[] | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => {
    document.title = "Missions - Leaderboard - Rust4GW";
    askPlaces().then(setRows, (error: unknown) => setFailed(error instanceof Error ? error.message : String(error)));
  }, []);
  const [before] = useState(() => readNow().map);
  // Another map in the bar is a question about that map
  const go = (map: MapOf | null, next: Mode) => (map && map.slug !== before ? location.assign(linkTo("leaderboard", map.slug, { mode: next })) : choose({ mode: next }));
  return (
    <>
      <Bar at="leaderboard" choose={go} />
      <main className="leaderboard">
        <div className="main">
          <Ways at="missions" mode={mode} />
          <section className="pane" aria-label="Missions">
            <div className="head">
              <h1>Best team for each mission</h1>
              <small>{count(missions.length, "mission")} so far</small>
            </div>
            <div className="choices">
              <ModeToggles {...listed} />
            </div>
            {rows ? (
              <div className="scrolls-x">
                <table>
                  <thead>
                    <tr>
                      <th>Mission and best team</th>
                      <th>Wins it</th>
                      <th className="number on-pc">Time</th>
                      <th className="number on-pc">Deaths</th>
                    </tr>
                  </thead>
                  <tbody>
                    {missions.map(({ id, name, modes }) => (
                      <MissionLine key={id} name={name} row={rows.find((it) => it.map === id && !it.farm && it.mode === mode)} rewards={modes[mode].rewards} to={linkToPlace({ map: id, farm: null, mode }, maps)} />
                    ))}
                  </tbody>
                </table>
              </div>
            ) : failed ? (
              <p className="empty wrong">The missions could not be loaded. {failed}</p>
            ) : (
              <LoadingPart what="Loading the missions" isBig />
            )}
          </section>
          {sizes.length > 0 && (
            <Ranking title={<h2>Best teams over all missions</h2>} listed={listed} game={game} maps={maps} before={sizes.length > 1 && <div className="choices"><SizeToggles {...listed} sizes={sizes} /></div>} />
          )}
        </div>
        <aside>
          <PlayYourself />
          <Help game={game} maps={maps} at="missions" />
          <section className="pane" aria-label="How the points work">
            <div className="head">
              <h2>How this works</h2>
            </div>
            <ul className="rules">
              <li>In one mission, whoever wins most often comes first. After that, fewer deaths count, and then the time.</li>
              <li>The points compare teams over all missions for {size} people. In each one, the best team has 100, and whoever needs twice as long has 50.</li>
              <li>A death costs 5% of the time that a mission usually takes, and a lost run counts as two and a half times that time.</li>
              <li>If a team has not played one of the missions yet, its worst one counts for that.</li>
              <li>We have played the known teams ourselves to begin with. Everybody who simulates here adds runs.</li>
            </ul>
          </section>
        </aside>
      </main>
    </>
  );
}

function MissionLine({ name, row, rewards, to }: { name: string; row: PlaceRow | undefined; rewards: Parameters<typeof rewardFor>[0] | null; to: string }) {
  const best = row?.best;
  const seconds = best?.result.seconds;
  const reward = seconds && rewards ? rewardFor(rewards, seconds) : null;
  return (
    <tr onClick={() => location.assign(to)}>
      <td className="mission">
        <a href={to}>
          <b>{name}</b>
        </a>
        {best ? (
          <span>
            <Classes of={best.members.map((it) => it.profession)} />
            <small>
              {nameOfTeam(best)}
              {best.by && ` by ${best.by}`}
            </small>
          </span>
        ) : (
          <small>Nobody has played it often enough yet</small>
        )}
        {best && <small className="on-phone">{[...(seconds ? [clock(seconds)] : []), ...(reward ? [reward.toLowerCase()] : []), `${tenths(best.result.deaths)} deaths`].join(", ")}</small>}
      </td>
      <td>
        <Share of={best ?? null} />
      </td>
      <td className="number on-pc">
        {seconds && clock(seconds)}
        {reward && <small>{reward}</small>}
      </td>
      <td className="number on-pc">{best && tenths(best.result.deaths)}</td>
    </tr>
  );
}

/** `place` is the mission, or nothing if one still has to choose it. */
export function PlayYourself({ place, maps = [] }: { place?: Place; maps?: readonly MapOf[] }) {
  const map = place && maps.find((it) => it.id === place.map);
  return (
    <section className="pane help" aria-label="Your own team">
      <div className="head">
        <h2>Your own team</h2>
      </div>
      <p className="about">
        {place
          ? "Take the team from your build editor into this mission. It plays up to 20 runs here in your browser, and shows how often you win, who dies and where it goes wrong."
          : "The build editor plays every mission here with your own team. Choose the mission next to Simulate, and see how often you win, who dies and where it goes wrong."}
      </p>
      <div className="card-buttons">
        <a className="button" href={linkTo("build-editor", null, { map: map?.slug, mode: place?.mode })}>
          <Sign of="flag" size={14} />
          {place ? "Play it with my team" : "Open the build editor"}
        </a>
      </div>
    </section>
  );
}

/** Why the known teams lose it. */
export function HowLost({ place }: { place: Place }) {
  const [mission, setMission] = useState<MeasuredMission | null>(null);
  useEffect(() => void loadMissions().then((all) => setMission(all.find((it) => it.map === place.map && it.mode === place.mode) ?? null), console.error), []);
  if (!mission || mission.lost.length === 0) return null;
  const lost = mission.lost.reduce((sum, [, runs]) => sum + runs, 0);
  return (
    <section className="pane" aria-label="How it is lost">
      <div className="head">
        <h2>How it is lost</h2>
        <small>{`${lost} of ${count(mission.runs, "run")} of the ${mission.teams.length} known teams`}</small>
      </div>
      <div className="scrolls-x">
        <table className="how-lost">
          <thead>
            <tr>
              <th>What happened</th>
              <th>How often</th>
              <th className="number">After about</th>
            </tr>
          </thead>
          <tbody>
            {mission.lost.map(([why, runs, seconds]) => (
              <tr key={why}>
                <td>{capital(why)}</td>
                <td>
                  <span className="rate-of">
                    <span className="bar is-fair" style={{ "--part": `${(100 * runs) / lost}%` }} />
                    {`${Math.round((100 * runs) / lost)}%`}
                  </span>
                </td>
                <td className="number">{clock(seconds)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}
