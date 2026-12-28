// The leaderboard of one place: /leaderboard/wajjun-bazaar

import { useEffect, useMemo, useState } from "react";
import type { Game } from "../build-editor/numbers";
import { readTeam, type Mode, type Team } from "../build-editor/team";
import { Classes, clock } from "../measured/maps";
import type { MapOf } from "../site/data";
import { linkTo, setAddress } from "../site/now";
import { Sign, SkillTile } from "../site/ui";
import { capital, count } from "../site/words";
import { Bar as SkillBar } from "../team-finder/choose";
import { OpenButton } from "../team-finder/open";
import { askBoard, askTested } from "./calls";
import { Help } from "./help";
import { LEAST_CHECKED, LEAST_RUNS, type Board, type Place, type Placed } from "./leaderboard";
import { Share } from "./places";
import { skillsOf } from "./skills";
import { linkToPlace, nameOfPlace, nameOfTeam, rateOf, tenths } from "./words";

/** Lines before "Show all". */
const SHOWN = 20;
/** Skills in the list below. */
const SKILLS = 12;

export function PlaceBoard({ place, game, maps }: { place: Place; game: Game; maps: readonly MapOf[] }) {
  const [board, setBoard] = useState<Board | null>(null);
  const [failed, setFailed] = useState("");
  const [isAll, showAll] = useState(false);
  const [chosen, setChosen] = useState(() => new URLSearchParams(location.search).get("team"));
  const map = maps.find((it) => it.id === place.map) ?? null;
  const isMission = game.facts.maps.some((it) => it.id === place.map && it.isMission);
  useEffect(() => {
    document.title = `${nameOfPlace(place, maps)} - Leaderboard - Rust4GW`;
    askBoard({ data: place }).then(setBoard, (error: unknown) => setFailed(error instanceof Error ? error.message : String(error)));
  }, []);
  const choose = (id: string | null) => {
    setChosen(id);
    setAddress({ team: id });
  };
  const skills = useMemo(() => skillsOf(board?.placed ?? []).slice(0, SKILLS), [board]);
  const placed = board?.placed ?? [];
  const shown = isAll ? placed : placed.slice(0, SHOWN);
  const line = (it: Placed, rank: number | null) => <TeamLine key={it.id} placed={it} rank={rank} isOpen={it.id === chosen} choose={choose} game={game} place={place} />;
  const verb = place.farm ? "Success" : isMission ? "Wins it" : "Clears it";
  const other: Mode = place.mode === "hard" ? "normal" : "hard";
  return (
    <main className="leaderboard">
      <div className="main">
        <section className="pane" aria-label="Teams">
          <div className="head">
            <h1>{`${nameOfPlace(place, maps)}, ${place.mode} mode`}</h1>
            {!place.farm && (
              <a className="last" href={linkToPlace({ ...place, mode: other }, maps)}>
                {capital(other)} mode
              </a>
            )}
          </div>
          {placed.length > 0 && (
            <div className="scrolls-x">
              <table>
                <thead>
                  <tr>
                    <th />
                    <th>Team</th>
                    <th>{verb}</th>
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
              No team is on this leaderboard yet. A team needs {LEAST_RUNS} runs, and our server plays {LEAST_CHECKED} of them again. Press "Help on this map" to add some.
            </p>
          )}
          {!board && <p className={failed ? "empty wrong" : "empty"}>{failed ? `This leaderboard could not be loaded. ${failed}` : "Loading"}</p>}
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
        {skills.length > 0 && (
          <section className="pane" aria-label="Skills">
            <div className="head">
              <h2>Skills that make a difference</h2>
              <small>Runs that teams with and without the skill clear</small>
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
              <a href={linkTo("leaderboard", null, { mode: place.mode })}>
                <Sign of="podium" size={18} />
                <span>
                  <b>All leaderboards</b>
                  <small>The best team of each map</small>
                </span>
              </a>
            </li>
          </ul>
        </section>
      </aside>
    </main>
  );
}

function TeamLine({ placed, rank, isOpen, choose, game, place }: { placed: Placed; rank: number | null; isOpen: boolean; choose: (id: string | null) => void; game: Game; place: Place }) {
  const { id, members, result, by, shared, isHelped, isEarlier } = placed;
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
              <small className="on-phone">{[...(result.seconds ? [clock(result.seconds)] : []), `${tenths(result.deaths)} deaths`].join(", ")}</small>
              {notes.length > 0 && <small title={isEarlier ? "The simulation has changed since these runs. The team is played again when somebody helps." : undefined}> {notes.join(", ")}</small>}
            </span>
          </button>
        </td>
        <td>
          <Share of={placed} />
        </td>
        <td className="number on-pc">{result.seconds && clock(result.seconds)}</td>
        <td className="number on-pc">{tenths(result.deaths)}</td>
      </tr>
      {isOpen && (
        <tr className="opened">
          <td colSpan={5}>
            <Opened placed={placed} game={game} place={place} shared={shared} />
          </td>
        </tr>
      )}
    </>
  );
}

function Opened({ placed, game, place, shared }: { placed: Placed; game: Game; place: Place; shared: string | null }) {
  const [team, setTeam] = useState<Team | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => {
    askTested({ data: { id: placed.id } }).then(
      (text) => {
        const read = readTeam(game.basics, JSON.parse(text));
        const heroes = new Map(game.facts.heroes.map((it) => [it.id, it.name]));
        if (!read) return setFailed("This team is not there any more.");
        const members = read.members.map((it) => ({ ...it, name: it.hero === null ? "You" : (heroes.get(it.hero) ?? "Hero") }));
        setTeam({ ...read, ...place, members, name: placed.name ?? `Leaderboard ${placed.id.slice(0, 4)}` });
      },
      (error: unknown) => setFailed(error instanceof Error ? error.message : String(error)),
    );
  }, []);
  return (
    <div className="opened-team">
      <ul className="shared-members">
        {(team?.members ?? []).map((it, at) => (
          <li key={at}>
            <span>
              <b>{it.name}</b>
              <small>{[it.profession, it.secondary].filter((it) => it !== null).map(capital).join(" and ")}</small>
            </span>
            <SkillBar game={game} member={it} />
          </li>
        ))}
      </ul>
      {failed && <p className="wrong">{failed}</p>}
      {team && (
        <div className="row">
          <OpenButton game={game} team={team} text="Open in the build editor" />
          <OpenButton game={game} team={team} runs={1} text="Watch a run" />
          {shared && (
            <a className="button" href={linkTo("shared", shared)}>
              See who shares it
            </a>
          )}
          <span className="quiet">{`Our server has played ${count(placed.checked, "of its runs", "of its runs")} again.`}</span>
        </div>
      )}
    </div>
  );
}
