// The order in which skills were used: one fight over time, how fights begin, and what comes after what.

import { useMemo, useState } from "react";
import type { Part } from "./events";
import { capital } from "../site/words";
import { capitalRun, clock, number, tenths, type Fight } from "./runs";
import { followers, openings } from "./sums";
import { nameOf, nameOfFight, percent, SkillName, useSome, type About } from "./tables";
import { SIZES, Timeline, windowOf, WORDS_OF_END, wordsOfTarget, type Size } from "./timeline";
import { Choose, hint, SkillPicture } from "./ui";

/** As many skills as a bar has. */
const PLACES = 8;

export function Rotation(props: About & { first: number }) {
  const { parts, who, look, team, first } = props;
  // Only one run can be shown over time
  const part = parts[0]!;
  const { fights } = part;
  const [at, setAt] = useState(0);
  const [size, setSize] = useState<Size>("Medium");
  const [withFoes, setWithFoes] = useState(false);
  const fight = fights[Math.min(at, fights.length - 1)];
  if (!fight) return <p className="quiet">There was no fight.</p>;
  return (
    <>
      <section>
        <h3>
          The fight at {nameOfFight(fight)}
          {parts.length > 1 && ` in ${capitalRun(part.run, first).toLowerCase()}`}
        </h3>
        <div className="which">
          {fights.length > 1 && (
            <>
              <button type="button" disabled={at === 0} onClick={() => setAt(at - 1)}>
                Fight before
              </button>
              <button type="button" disabled={at >= fights.length - 1} onClick={() => setAt(at + 1)}>
                Next fight
              </button>
            </>
          )}
          <Choose label="Size" value={size} groups={[{ choices: Object.keys(SIZES).map((it) => ({ value: it, text: it })) }]} choose={(it) => setSize(it as Size)} />
          {who === null ? (
            <label className="check">
              <input type="checkbox" checked={withFoes} onChange={(event) => setWithFoes(event.currentTarget.checked)} />
              Also show the skills of foes
            </label>
          ) : (
            <button type="button" onClick={() => look(null)}>
              Show the whole party
            </button>
          )}
        </div>
        {who === null ? (
          <p className="quiet">
            Choose a member to see the recharge of each skill and all effects over time:{" "}
            {team.members.map((it, member) => (
              <>
                {member > 0 && ", "}
                <button key={member} type="button" className="plain" onClick={() => look(member)}>
                  {it.name}
                </button>
              </>
            ))}
          </p>
        ) : (
          <LegendOfLanes />
        )}
        <Timeline {...props} part={part} fight={fight} size={size} withFoes={withFoes} />
      </section>
      <Order {...props} part={part} fight={fight} />
      <Openings {...props} />
      {who !== null && <Followers {...props} who={who} />}
    </>
  );
}

function LegendOfLanes() {
  return (
    <ul className="legend of-lanes">
      <li>
        <i className="use" /> Being used
      </li>
      <li>
        <i className="use lost" /> Interrupted, or it did nothing
      </li>
      <li>
        <i className="again" /> Recharging
      </li>
      <li>
        <i className="unpaid" /> Not enough energy or adrenaline
      </li>
      <li>
        <i className="free" /> Ready, but not used
      </li>
      <li>
        <i className="dead" /> Dead
      </li>
    </ul>
  );
}

function Order({ game, team, part, fight, who }: About & { part: Part; fight: Fight }) {
  const [from, to] = windowOf(part, fight);
  const uses = part.told.uses.filter((it) => it.from >= from && it.from <= to && (who === null ? it.by.is === "member" : it.by.member === who));
  const [some, more] = useSome(uses);
  if (uses.length === 0) {
    return (
      <section>
        <h3>No skill was used in this fight</h3>
      </section>
    );
  }
  return (
    <section>
      <h3>Every skill of this fight in its order</h3>
      <table className="each">
        <thead>
          <tr>
            <th className="number">At</th>
            {who === null && <th>Member</th>}
            <th>Skill</th>
            <th>On</th>
            <th className="number">Seconds to use it</th>
            <th className="number">Energy</th>
            <th>What went wrong</th>
          </tr>
        </thead>
        <tbody>
          {some.map((it, at) => (
            <tr key={at}>
              <td className="number">{clock(it.from)}</td>
              {who === null && <td>{nameOf(team, it.by)}</td>}
              <td>
                <SkillName game={game} id={it.skill} none="" />
              </td>
              <td>{capital(wordsOfTarget(team, it))}</td>
              <td className="number">{it.to > it.from ? tenths((it.to - it.from) / 1_000) : "At once"}</td>
              <td className="number">{it.energy > 0 ? number(it.energy) : ""}</td>
              <td>{WORDS_OF_END[it.end]}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {more}
    </section>
  );
}

/** The most frequent first, in percent of all. */
function mostOf(counts: Map<number, number>[]): { skill: number; percent: number }[] {
  const all = new Map<number, number>();
  for (const it of counts) for (const [skill, times] of it) all.set(skill, (all.get(skill) ?? 0) + times);
  const times = [...all.values()].reduce((sum, it) => sum + it, 0);
  return [...all].map(([skill, own]) => ({ skill, percent: (100 * own) / times })).sort((a, b) => b.percent - a.percent);
}

function Openings({ game, team, parts, who }: About) {
  const rows = useMemo(() => {
    const members = team.members.map((_, at) => at).filter((at) => who === null || at === who);
    return members.map((member) => {
      const all = parts.map((it) => openings(it, member, PLACES));
      return { member, places: Array.from({ length: PLACES }, (_, at) => mostOf(all.map((it) => it[at]!))) };
    });
  }, [parts, team, who]);
  return (
    <section>
      <h3>How a fight begins</h3>
      <p className="quiet">
        The skill that was most often the first, second and so on, and in how many percent of the fights that had so many. Skills that were used
        shortly before a fight belong to it.
      </p>
      <table className="places">
        <thead>
          <tr>
            <th>Member</th>
            {Array.from({ length: PLACES }, (_, at) => (
              <th key={at}>{at + 1}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map(({ member, places }) => (
            <tr key={member}>
              <td>{team.members[member]!.name}</td>
              {places.map((all, at) => {
                const most = all[0];
                if (!most) return <td key={at} />;
                const card = () => (
                  <div className="card">
                    <h4>Skill {at + 1} in a fight</h4>
                    {all.slice(0, 6).map((it) => (
                      <p key={it.skill}>
                        {percent(it.percent)} {game.skillName(it.skill)}
                      </p>
                    ))}
                  </div>
                );
                return (
                  <td key={at}>
                    <span className="skill" {...hint(card)}>
                      <SkillPicture game={game} id={most.skill} />
                      <span className="unseen">{game.skillName(most.skill)}</span>
                      {percent(most.percent)}
                    </span>
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

const MOST_NEXT = 4;

function Followers({ game, team, parts, who }: About & { who: number }) {
  const rows = useMemo(() => {
    const all = parts.map((it) => followers(it, who));
    const skills = [...new Set(all.flatMap((it) => [...it.keys()]))];
    const own = skills.map((skill) => {
      const counts = all.flatMap((it) => it.get(skill) ?? []);
      const times = counts.reduce((sum, it) => sum + [...it.values()].reduce((own, next) => own + next, 0), 0);
      return { skill, times: times / parts.length, next: mostOf(counts) };
    });
    return own.sort((a, b) => b.times - a.times);
  }, [parts, who]);
  return (
    <section>
      <h3>Which skill came after which</h3>
      {rows.length === 0 ? (
        <p className="quiet">{team.members[who]!.name} never used two skills in a fight.</p>
      ) : (
        <table className="each">
          <thead>
            <tr>
              <th>After</th>
              <th className="number">Times</th>
              <th>Came</th>
            </tr>
          </thead>
          <tbody>
            {rows.map(({ skill, times, next }) => (
              <tr key={skill}>
                <td>
                  <SkillName game={game} id={skill} none="" />
                </td>
                <td className="number">{tenths(times)}</td>
                <td>
                  <span className="nexts">
                    {next.slice(0, MOST_NEXT).map((it) => (
                      <span key={it.skill} className="skill">
                        <SkillPicture game={game} id={it.skill} />
                        {game.skillName(it.skill)} {percent(it.percent)}
                      </span>
                    ))}
                  </span>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </section>
  );
}
