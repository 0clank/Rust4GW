// The leaderboard of one place: /leaderboard/wajjun-bazaar

import { useEffect, useMemo, useState } from "react";
import type { Rewards } from "../build-editor/facts";
import type { Game } from "../build-editor/numbers";
import type { Mode } from "../build-editor/team";
import type { Tally } from "../comments/comments";
import { CommentsOn, useTallies, Worked } from "../comments/said";
import { Classes } from "../measured/maps";
import type { MapOf } from "../site/data";
import { LoadingPart } from "../site/loading";
import { linkTo, setAddress } from "../site/now";
import { Sign, SkillTile } from "../site/ui";
import { capital, clock, count } from "../site/words";
import { askBoard } from "./calls";
import { Help } from "./help";
import { LEAST_CHECKED, LEAST_RUNS, type Board, type Place, type Placed } from "./leaderboard";
import { Opened } from "./opened";
import { HowLost, PlayYourself } from "./missions";
import { Share, Ways } from "./places";
import { skillsOf } from "./skills";
import { linkToMissions, linkToPlace, linkToPlaces, nameOfPlace, nameOfTeam, rateOf, rewardFor, saidOf, tenths } from "./words";

/** Lines before "Show all". */
const SHOWN = 20;
/** Skills in the list below. */
const SKILLS = 12;

export function PlaceBoard({ place, game, maps }: { place: Place; game: Game; maps: readonly MapOf[] }) {
  const [board, setBoard] = useState<Board | null>(null);
  const [failed, setFailed] = useState("");
  const [isAll, showAll] = useState(false);
  const [tallies, countAgain] = useTallies(place);
  const [chosen, setChosen] = useState(() => new URLSearchParams(location.search).get("team"));
  const map = maps.find((it) => it.id === place.map) ?? null;
  const mission = game.facts.maps.find((it) => it.id === place.map && it.isMission);
  const rewards = mission?.modes[place.mode].rewards ?? null;
  useEffect(() => {
    document.title = `${nameOfPlace(place, maps)} - Leaderboard - Rust4GW`;
    askBoard({ data: place }).then(setBoard, (error: unknown) => setFailed(error instanceof Error ? error.message : String(error)));
  }, []);
  const choose = (id: string | null) => {
    setChosen(id);
    setAddress({ team: id });
  };
  // Of our own runs only the best teams are here, which would say little about their skills
  const skills = useMemo(() => skillsOf(board?.placed.filter((it) => !it.isOurs) ?? []).slice(0, SKILLS), [board]);
  const placed = board?.placed ?? [];
  const shown = isAll ? placed : placed.slice(0, SHOWN);
  /** Only once somebody has said something. */
  const hasGame = placed.some((it) => tallies[it.id]);
  const line = (it: Placed, rank: number | null) => (
    <TeamLine key={it.id} placed={it} rank={rank} isOpen={it.id === chosen} choose={choose} game={game} maps={maps} place={place} rewards={rewards} said={tallies[it.id]} hasGame={rank !== null && hasGame} countAgain={countAgain} />
  );
  const verb = place.farm ? "Success" : mission ? "Wins it" : "Clears it";
  const other: Mode = place.mode === "hard" ? "normal" : "hard";
  return (
    <main className="leaderboard">
      <div className="main">
        <Ways at={mission ? "missions" : "maps"} mode={place.mode} />
        <section className="pane" aria-label="Teams">
          <div className="head">
            <h1>{`${nameOfPlace(place, maps)}, ${place.mode} mode`}</h1>
            {!place.farm && (
              <a className="last" href={linkToPlace({ ...place, mode: other }, maps)}>
                {capital(other)} mode
              </a>
            )}
          </div>
          {rewards && (
            <p className="about-rewards">
              {"masterAlive" in rewards
                ? `Master’s reward with ${rewards.masterAlive} of those alive whom you protect, expert’s reward with ${rewards.expertAlive}.`
                : `Master’s reward below ${clock(rewards.masterBelow)}, expert’s reward below ${clock(rewards.expertBelow)}.`}
            </p>
          )}
          {placed.length > 0 && (
            <div className="scrolls-x">
              <table>
                <thead>
                  <tr>
                    <th />
                    <th>Team</th>
                    <th>{verb}</th>
                    {hasGame && <th className="on-pc">In the game</th>}
                    <th className="number on-pc">Time</th>
                    <th className="number on-pc">Deaths</th>
                  </tr>
                </thead>
                <tbody>{shown.map((it, at) => line(it, at + 1))}</tbody>
              </table>
            </div>
          )}
          {placed.length > SHOWN && (
            <button type="button" className="plain more" onClick={() => showAll(!isAll)}>
              {isAll ? "Show only the best" : `Show all ${placed.length}`}
            </button>
          )}
          {board && placed.length === 0 && (
            <p className="empty">
              No team is on this leaderboard yet. A team needs {LEAST_RUNS} runs, and our server plays {LEAST_CHECKED} of them again. Press "{mission ? "Help in this mission" : "Help on this map"}" to add some.
            </p>
          )}
          {!board && (failed ? <p className="empty wrong">This leaderboard could not be loaded. {failed}</p> : <LoadingPart what="Loading the leaderboard" isBig />)}
        </section>
        {board && board.waiting.length > 0 && (
          <section className="pane" aria-label="Waiting">
            <div className="head">
              <h2>Waiting for the check</h2>
              <small>Our server plays some of their runs again, which can take some hours.</small>
            </div>
            <div className="scrolls-x">
              <table>
                <tbody>{board.waiting.slice(0, SHOWN).map((it) => line(it, null))}</tbody>
              </table>
            </div>
          </section>
        )}
        {mission && <HowLost place={place} />}
        {skills.length > 0 && (
          <section className="pane" aria-label="Skills">
            <div className="head">
              <h2>Skills that make a difference</h2>
              <small>Runs that teams with and without the skill {mission ? "win" : "clear"}</small>
            </div>
            <div className="scrolls-x">
              <table className="skill-ranks">
                <thead>
                  <tr>
                    <th>Skill</th>
                    <th className="number">Teams</th>
                    <th className="number">With it</th>
                    <th className="number">Without it</th>
                  </tr>
                </thead>
                <tbody>
                  {skills.map((it) => {
                    const skill = game.skills.get(it.id);
                    return (
                      <tr key={it.id}>
                        <td>
                          <span className="named">
                            <SkillTile name={skill?.name ?? ""} profession={skill?.profession ?? null} elite={skill?.elite ?? false} />
                            {game.skillName(it.id)}
                          </span>
                        </td>
                        <td className="number">{it.teams}</td>
                        <td className="number">{Math.round(rateOf(it.with) * 100)}%</td>
                        <td className="number">{Math.round(rateOf(it.without) * 100)}%</td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          </section>
        )}
      </div>
      <aside>
        {mission && <PlayYourself place={place} maps={maps} />}
        {!place.farm && <Help game={game} maps={maps} at={place} />}
        <section className="pane" aria-label="More">
          <ul className="links">
            {map && !place.farm && (
              <li>
                <a href={linkTo("team-finder", null, { map: map.slug, mode: place.mode })}>
                  <Sign of="cup" size={18} />
                  <span>
                    <b>Team finder</b>
                    <small>The best team with what you have</small>
                  </span>
                </a>
              </li>
            )}
            <li>
              <a href={mission ? linkToMissions(place.mode) : linkToPlaces(place.mode)}>
                <Sign of="podium" size={18} />
                <span>
                  <b>{mission ? "All missions" : "All leaderboards"}</b>
                  <small>The best team of each {mission ? "mission" : "map"}</small>
                </span>
              </a>
            </li>
          </ul>
        </section>
      </aside>
    </main>
  );
}

interface Line {
  placed: Placed;
  rank: number | null;
  isOpen: boolean;
  choose: (id: string | null) => void;
  game: Game;
  maps: readonly MapOf[];
  place: Place;
  /** Only of a mission. */
  rewards: Rewards | null;
  /** What players say who have played it in the game. */
  said: Tally | undefined;
  /** Whether the table has a column for that. */
  hasGame: boolean;
  countAgain: () => void;
}
function TeamLine({ placed, rank, isOpen, choose, game, maps, place, rewards, said, hasGame, countAgain }: Line) {
  const { id, members, result, by, isHelped, isEarlier, isOurs, checked } = placed;
  const reward = rewards && result.seconds ? rewardFor(rewards, result.seconds) : null;
  const notes = [...(isHelped ? ["with consumables"] : []), ...(isEarlier ? ["earlier version"] : [])];
  return (
    <>
      <tr className={isOpen ? "is-open" : undefined} onClick={() => choose(isOpen ? null : id)}>
        <td className="number quiet">{rank}</td>
        <td className="team">
          <button type="button" className="bare" aria-expanded={isOpen}>
            <Classes of={members.map((it) => it.profession)} />
            <span>
              <b>{nameOfTeam(placed)}</b>
              {by && <small> by {by}</small>}
              <small className="on-phone">{[...(result.seconds ? [clock(result.seconds)] : []), ...(reward ? [reward.toLowerCase()] : []), `${tenths(result.deaths)} deaths`, ...saidOf(said)].join(", ")}</small>
              {notes.length > 0 && <small title={isEarlier ? "The simulation has changed since these runs. The team is played again when somebody helps." : undefined}> {notes.join(", ")}</small>}
            </span>
          </button>
        </td>
        <td>
          <Share of={placed} />
        </td>
        {hasGame && (
          <td className="on-pc">
            <Worked of={said} />
          </td>
        )}
        <td className="number on-pc">
          {result.seconds && clock(result.seconds)}
          {reward && <small>{reward}</small>}
        </td>
        <td className="number on-pc">{tenths(result.deaths)}</td>
      </tr>
      {isOpen && (
        <tr className="opened">
          <td colSpan={hasGame ? 6 : 5}>
            <Opened of={placed} game={game} place={place} note={isOurs ? "We have played these runs ourselves." : `Our server has played ${count(checked, "of its runs", "of its runs")} again.`}>
              <CommentsOn about={{ team: id, at: place }} places={[place]} maps={maps} changed={countAgain} />
            </Opened>
          </td>
        </tr>
      )}
    </>
  );
}
