// A team for beginners below the steps of a stage: who is in it, how it did in the simulation, and what one has to buy for it.

import { useState } from "react";
import { Members } from "../shared/members";
import { slugOf } from "../site/data";
import { LoadingPart } from "../site/loading";
import { linkTo } from "../site/now";
import { useOwned } from "../site/owned";
import { SkillTile } from "../site/ui";
import { amount } from "../site/words";
import { ClassButtons } from "../team-finder/choose";
import { OpenButton } from "../team-finder/open";
import { lessonsOf, skillsToBuy } from "./buy";
import { teamOf } from "./made";
import type { Loaded } from "./page";
import { PLACES, RESULTS, sumOf, type Result } from "./results";
import type { Extra } from "./steps";
import type { TeamKey } from "./teams";

interface Props {
  what: Extra;
  loaded: Loaded | null;
  failed: string;
  profession: string;
  play: (profession: string) => void;
}

/** For a skill at a trainer, with and without Reforged Mode: https://wiki.guildwars.com/wiki/Skill_trainer */
const MOST_GOLD = { reforged: 500, before: 1_000 };

export function TeamOf({ what, loaded, failed, profession, play }: Props) {
  const [hasZhed, setZhed] = useState(false);
  const key: TeamKey = what === "stronger" ? "next" : hasZhed ? "first" : "early";
  return (
    <div className="beginner-team">
      <div className="team-head">
        <h3>{what === "stronger" ? "The next team" : "The team"}</h3>
        <ClassButtons chosen={[profession]} choose={(all) => play(all.find((it) => it !== profession) ?? profession)} />
      </div>
      {what === "team" ? (
        <>
          <p>
            No elite skills, no runes, no upgrades on the weapons.{" "}
            {hasZhed ? "Zhed comes later in the story of Nightfall. Vekk from Eye of the North can have his place, with the same build." : "Koss fills the last place until you have Zhed or Vekk, who do better there."}
          </p>
          <div className="toggles">
            <button type="button" aria-pressed={!hasZhed} onClick={() => setZhed(false)}>
              With Koss
            </button>
            <button type="button" aria-pressed={hasZhed} onClick={() => setZhed(true)}>
              With Zhed or Vekk
            </button>
          </div>
        </>
      ) : (
        <p>The same team with cheap runes, Word of Healing for Dunkoro, and Norgu with Energy Surge instead of Melonni.</p>
      )}
      {loaded ? <Known {...loaded} team={key} profession={profession} /> : failed ? <p className="wrong">The team could not be loaded. {failed}</p> : <LoadingPart what="Loading the team" />}
    </div>
  );
}

const shareOf = ({ runs, won }: Result) => `${won} of ${runs}`;

function HowItDid({ team, profession }: { team: TeamKey; profession: string }) {
  const results = RESULTS.normal[team];
  const at = (map: number) => Object.values(results[map] ?? {});
  const own = sumOf(PLACES.filter((it) => !it.isMission).map(({ map }) => results[map]?.[profession]));
  return (
    <>
      <table className="how-it-did">
        <caption>Simulated runs in normal mode, over all ten classes as the player</caption>
        <thead>
          <tr>
            <th>Where</th>
            <th className="number">Won</th>
            <th className="number">Deaths in a run</th>
          </tr>
        </thead>
        <tbody>
          {PLACES.map(({ map, slug, name, isMission }) => {
            const sum = sumOf(at(map));
            const share = sum.won / Math.max(1, sum.runs);
            return (
              <tr key={map}>
                <td>
                  <a href={isMission ? linkTo("campaign", slug) : linkTo("map-viewer", null, { map: slug, mode: "normal" })}>{name}</a>
                  {isMission && <small> Mission</small>}
                </td>
                <td className={`number ${share >= 0.75 ? "good" : share >= 0.4 ? "fair" : "bad"}`}>{shareOf(sum)}</td>
                <td className="number">{(sum.deaths / Math.max(1, sum.runs)).toFixed(1)}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
      <p className="quiet">
        {`With you as a ${profession}, it cleared the four areas in ${shareOf(own)} runs. `}
        {team === "next" && `In hard mode it won ${shareOf(RESULTS.hard)}. `}
        In Vizunah Square runs are mostly lost because Master Togo dies, which happens to stronger teams too. Everybody is level 20 there with the best armor. In the game a run can go differently, also because you play it and not a bot.
      </p>
    </>
  );
}

function Known({ game, sources, team, profession }: Loaded & { team: TeamKey; profession: string }) {
  const made = teamOf(game, team, profession);
  const [owned, tick] = useOwned("skills");
  const skillOf = (name: string) => game.facts.skills.find((it) => it.name === name);
  const toBuy = skillsToBuy(team, profession, (it) => skillOf(it)?.elite ?? false);
  const left = toBuy.filter((it) => !owned.has(slugOf(it))).length;
  return (
    <>
      <Members game={game} members={made.members} />
      <div className="toggles">
        <OpenButton game={game} team={made} text="Open it in the build editor" isMain={false} />
        {team === "next" && <OpenButton game={game} team={made} to="shopping-list" text="Where to get its elites and runes" isMain={false} />}
      </div>
      <HowItDid team={team} profession={profession} />
      <details>
        <summary>
          <b>Skills to buy</b> <span>{left === 0 ? "You have all of them" : `${left} left`}</span>
        </summary>
        {left > 0 && <p>{`They cost ${amount(left * MOST_GOLD.reforged)} gold at most in Reforged Mode, and ${amount(left * MOST_GOLD.before)} without it. Your heroes bring all others. Tick what you have.`}</p>}
        {lessonsOf(sources, toBuy).map(({ trainer, skills }) => (
          <section key={trainer} className="lesson">
            <h4>
              <a href={linkTo("npcs", slugOf(trainer))}>{trainer}</a>
              {` in ${TOWNS[trainer]}`}
            </h4>
            <ul>
              {skills.map((it) => (
                <li key={it}>
                  <label className="check">
                    <input type="checkbox" checked={owned.has(slugOf(it))} onChange={(event) => tick(slugOf(it), event.currentTarget.checked)} />
                    <SkillTile name={it} profession={skillOf(it)?.profession ?? null} elite={false} />
                    <span>{it}</span>
                  </label>
                </li>
              ))}
            </ul>
          </section>
        ))}
      </details>
    </>
  );
}

const TOWNS: Record<string, string> = { Tohn: "Kamadan", Michiko: "Kaineng Center" };
