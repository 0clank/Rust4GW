// How each member used its skills: how often, how fast they were there again, and how long they waited to be used.

import { useMemo } from "react";
import { Shares } from "./charts";
import type { Game } from "./numbers";
import { number, tenths } from "./runs";
import { across, damageBySkill, EMPTY_DAMAGE, EMPTY_HEALING, EMPTY_STOPPED, EMPTY_USAGE, healingBySkill, interruptions, usage, type Mean, type Stopped } from "./sums";
import { byMost, Cell, nameOf, percent, SkillName, useSome, words, type About } from "./tables";
import type { Team } from "./team";
import { hint } from "./ui";

type Usage = Mean<{ skill: number }, keyof typeof EMPTY_USAGE>;

const sharesOf = ({ mean }: Usage) => [
  { name: "Being used", percent: mean.using ?? 0 },
  { name: "Recharging", percent: mean.recharging ?? 0 },
  { name: "Not enough energy or adrenaline", percent: mean.unpaid ?? 0 },
];

/** What the bars of time are made of. The colors are those of `Shares`. */
export function LegendOfTime() {
  return (
    <ul className="legend of-time">
      <li>
        <i className="color-0" /> Being used
      </li>
      <li>
        <i className="color-1" /> Recharging
      </li>
      <li>
        <i className="color-2" /> Not enough energy or adrenaline
      </li>
      <li>
        <i /> Ready, but not used
      </li>
    </ul>
  );
}

function TimeOf({ game, it }: { game: Game; it: Usage }) {
  const parts = sharesOf(it);
  const ready = it.mean.ready ?? 0;
  const card = () => (
    <div className="card">
      <h4>{game.skillName(it.of.skill)}</h4>
      <p className="quiet">Of the time in fights while alive</p>
      <table className="sum">
        <tbody>
          {[...parts, { name: "Ready, but not used", percent: ready }].map((own) => (
            <tr key={own.name}>
              <td>{own.name}</td>
              <td>{percent(own.percent)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
  return (
    <span className="time-of" {...hint(card)}>
      <Shares parts={parts} />
    </span>
  );
}

export function SkillTimes({ game, team, parts, who, look }: About) {
  const { used, damage, healing } = useMemo(() => {
    const bars = team.members.map((it) => it.skills);
    const byKey = <T extends { key: string }>(all: T[]) => new Map(all.map((it) => [it.key, it]));
    return {
      used: across(parts.map((it) => usage(it, bars)), EMPTY_USAGE),
      damage: byKey(across(parts.map(damageBySkill), EMPTY_DAMAGE)),
      healing: byKey(across(parts.map(healingBySkill), EMPTY_HEALING)),
    };
  }, [parts, team]);
  /** Points for each use, and nothing for what does not do any. */
  const forEach = (points: number | null | undefined, it: Usage) => {
    const each = (points ?? 0) / Math.max(1, it.mean.used ?? 0);
    return each >= 0.5 && (it.mean.used ?? 0) > 0 ? number(each) : "";
  };
  const members = team.members.map((_, at) => at).filter((at) => who === null || at === who);
  return (
    <>
      <section>
        <h3>How often, and how fast again</h3>
        <LegendOfTime />
        <table className="each usage">
          <thead>
            <tr>
              <th>Skill</th>
              <th className="number">Used</th>
              <th className="number">A minute</th>
              <th className="number" title="From one use to the next in the same fight">
                Seconds between uses
              </th>
              <th className="number">Seconds to recharge</th>
              <th className="number">Usual recharge</th>
              <th className="number">Seconds to use it</th>
              <th>Time in fights</th>
              <th className="number">Ready, but not used</th>
              <th className="number" title="Seconds from the start of a fight to the first use in it">
                First after
              </th>
              <th className="number">Fights with it</th>
              <th className="number" title="A hex let it fail, or its target died before. Of attacks with the weapon: shots that missed">
                Did nothing
              </th>
              <th className="number" title="Interrupted, knocked down or dead before it was done">
                Stopped
              </th>
              <th className="number">Energy</th>
              <th className="number">Damage each</th>
              <th className="number">Healing each</th>
            </tr>
          </thead>
          {members.map((member) => {
            const rows = used.filter((it) => it.of.by.member === member).sort((a, b) => Number(a.of.skill === 0) - Number(b.of.skill === 0) || byMost("used")(a, b));
            const { name } = team.members[member]!;
            return (
              <tbody key={member}>
                {who === null && (
                  <tr className="group">
                    <th colSpan={16}>
                      <button type="button" className="plain" onClick={() => look(member)}>
                        {name}
                      </button>
                    </th>
                  </tr>
                )}
                {rows.map((it) => {
                  const { skill, by } = it.of;
                  const known = game.skills.get(skill);
                  const isWeapon = skill === 0;
                  const key = `${by.key} ${skill}`;
                  return (
                    <tr key={it.key} className={it.mean.used === 0 ? "unused" : ""}>
                      <td>
                        <SkillName game={game} id={skill} none="Attacks with the weapon" />
                      </td>
                      <td className="number">{it.mean.used === 0 ? "Never" : words(it, "used")}</td>
                      <Cell it={it} of="each_minute" show={tenths} />
                      <Cell it={it} of="gap" show={tenths} />
                      <Cell it={it} of="recharge" show={tenths} />
                      <td className="number quiet">{known?.adrenaline ? "By adrenaline" : (known?.recharge ?? "")}</td>
                      <Cell it={it} of="cast" show={tenths} />
                      <td>{!isWeapon && <TimeOf game={game} it={it} />}</td>
                      {isWeapon ? <td /> : <Cell it={it} of="ready" show={percent} />}
                      <Cell it={it} of="first" show={tenths} />
                      {isWeapon ? <td /> : <Cell it={it} of="in_fights" show={percent} />}
                      <Cell it={it} of="failed" show={tenths} />
                      <Cell it={it} of="stopped" show={tenths} />
                      <Cell it={it} of="energy" />
                      <td className="number">{forEach(damage.get(key)?.mean.points, it)}</td>
                      <td className="number">{forEach(healing.get(key)?.mean.useful, it)}</td>
                    </tr>
                  );
                })}
              </tbody>
            );
          })}
        </table>
      </section>
      <Interruptions game={game} team={team} parts={parts} who={who} look={look} />
    </>
  );
}

function Interruptions({ game, team, parts, who }: About) {
  const all = useMemo(() => across(parts.map(interruptions), EMPTY_STOPPED).sort(byMost("times")), [parts]);
  const isIt = (member: number) => who === null || member === who;
  const ofFoes = all.filter((it) => it.of.target.is === "foe" && it.of.by.is === "member" && isIt(it.of.by.member));
  const ofParty = all.filter((it) => it.of.target.is === "member" && isIt(it.of.target.member));
  return (
    <>
      <section>
        <h3>Skills of foes that were interrupted</h3>
        <StoppedList game={game} team={team} rows={ofFoes} />
      </section>
      <section>
        <h3>Skills of the party that were interrupted</h3>
        <StoppedList game={game} team={team} rows={ofParty} />
      </section>
    </>
  );
}

function StoppedList({ game, team, rows }: { game: Game; team: Team; rows: Mean<Stopped, "times">[] }) {
  const [some, more] = useSome(rows);
  if (rows.length === 0) return <p className="quiet">None.</p>;
  return (
    <>
      <table className="each">
        <thead>
          <tr>
            <th>Skill</th>
            <th>Of</th>
            <th className="number">Times</th>
            <th>By</th>
            <th>With</th>
          </tr>
        </thead>
        <tbody>
          {some.map((it) => (
            <tr key={it.key}>
              <td>
                <SkillName game={game} id={it.of.skill} none="Attack" />
              </td>
              <td>{nameOf(team, it.of.target)}</td>
              <Cell it={it} of="times" show={tenths} />
              <td>{nameOf(team, it.of.by)}</td>
              <td>
                <SkillName game={game} id={it.of.because} none="Attack" />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {more}
    </>
  );
}
