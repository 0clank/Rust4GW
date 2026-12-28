// The page with everything that the simulation knows about some runs. The short look is in results.tsx.

import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Lines } from "./charts";
import { partOf, type Owner, type Part } from "./events";
import { type Game } from "./numbers";
import { capital } from "../site/words";
import { Rotation } from "./rotation";
import { capitalRun, clock, count, endOf, listOf, number, tenths, type Death, type Fight, type Run } from "./runs";
import type { Session } from "./simulation";
import { SkillTimes } from "./skilltimes";
import {
  across,
  damageBetween,
  damageBySkill,
  eachSecond,
  effects,
  EMPTY_DAMAGE,
  EMPTY_EFFECT,
  EMPTY_ENERGY,
  EMPTY_FOE,
  EMPTY_HEALED,
  EMPTY_HEALING,
  EMPTY_MEMBER,
  EMPTY_POINTS,
  energyBySkill,
  foes,
  healingBetween,
  healingBySkill,
  isOfFoes,
  joinEffects,
  ofMembers,
  type Mean,
} from "./sums";
import {
  BarCell,
  byMost,
  Cell,
  EffectList,
  mostOf,
  nameOf,
  nameOfEffect,
  nameOfFight,
  percent,
  SkillName,
  sourcesOf,
  useSome,
  words,
  type About,
  type EffectRow,
} from "./tables";
import type { Team } from "./team";
import { Amount, Choose, hint, Icon } from "./ui";
import { kindOfEffect } from "./words";

export const TABS = {
  party: "Party",
  skills: "Skills and recharge",
  rotation: "Rotation",
  effects: "Buffs, hexes and conditions",
  damage: "Damage",
  healing: "Healing",
  energy: "Energy",
  deaths: "Deaths",
  foes: "Foes",
} as const;
export type Tab = keyof typeof TABS;

export function Details(props: {
  game: Game;
  session: Session;
  tab: Tab;
  who: number | null;
  /** The run and one of its fights, or nothing for all. */
  seed: number | null;
  fight: number | null;
  close: () => void;
}) {
  const { game, session, close } = props;
  const { team, runs } = session;
  const [tab, setTab] = useState(props.tab);
  const [who, setWho] = useState(props.who);
  const [seed, setSeed] = useState(props.seed);
  const [fight, setFight] = useState(props.fight);
  const top = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    top.current?.focus();
  }, []);
  const run = runs.length === 1 ? runs[0]! : runs.find((it) => it.seed === seed);
  const chosen = run && fight !== null ? run.fights[fight] : undefined;
  const parts = useMemo(() => (run ? [partOf(run, chosen ?? null)] : runs.map((it) => partOf(it, null))), [run, chosen, runs]);
  const about: About = { game, team, parts, who, look: setWho };
  const pages: Record<Tab, () => ReactNode> = {
    party: () => <Party {...about} fight={fight} lookAt={setFight} first={session.first} />,
    skills: () => <SkillTimes {...about} />,
    rotation: () => <Rotation key={`${run?.seed} ${fight}`} {...about} first={session.first} />,
    effects: () => <Effects {...about} />,
    damage: () => <Damage {...about} />,
    healing: () => <Healing {...about} />,
    energy: () => <Energy {...about} first={session.first} />,
    deaths: () => <Deaths key={`${run?.seed} ${fight} ${who}`} {...about} first={session.first} />,
    foes: () => <Foes {...about} />,
  };
  const names = parts.length > 1 ? `the mean of ${parts.length} runs, and after ± how far a run usually is from it` : null;
  return (
    <section className="pane details" aria-labelledby="details-title">
      <div className="head">
        <button type="button" onClick={close}>
          <Icon of="back" />
          Overview
        </button>
        <h2 id="details-title" ref={top} tabIndex={-1}>
          In detail
        </h2>
        <small>
          {team.name} on {session.map}
        </small>
      </div>
      <div className="which">
        {runs.length > 1 && (
          <Choose
            label="Run"
            value={run ? String(run.seed) : null}
            none={`All ${runs.length} runs`}
            groups={[{ choices: runs.map((it) => ({ value: String(it.seed), text: `${capitalRun(it, session.first)}, ${endOf(it).toLowerCase()}` })) }]}
            choose={(it) => {
              setSeed(it === null ? null : Number(it));
              setFight(null);
            }}
          />
        )}
        <Choose
          label="Fight"
          value={chosen ? String(fight) : null}
          none={run ? `All ${count(run.fights.length, "fight")}` : "All fights. Choose a run to look at one"}
          disabled={!run}
          groups={[{ choices: (run?.fights ?? []).map((it, at) => ({ value: String(at), text: nameOfFight(it) })) }]}
          choose={(it) => setFight(it === null ? null : Number(it))}
        />
        <Choose
          label="Who"
          value={who === null ? null : String(who)}
          none="The whole party"
          groups={[{ choices: team.members.map((it, at) => ({ value: String(at), text: it.name })) }]}
          choose={(it) => setWho(it === null ? null : Number(it))}
        />
      </div>
      <div className="tabs" role="group" aria-label="What to look at">
        {(Object.keys(TABS) as Tab[]).map((it) => (
          <button key={it} type="button" aria-pressed={it === tab} onClick={() => setTab(it)}>
            {TABS[it]}
          </button>
        ))}
      </div>
      <div className="body">
        {names && <p className="quiet">Numbers are {names}.</p>}
        {pages[tab]()}
      </div>
    </section>
  );
}

function Party({ team, parts, look, fight, lookAt, first }: About & { fight: number | null; lookAt: (fight: number | null) => void; first: number }) {
  const rows = useMemo(() => across(parts.map(ofMembers), EMPTY_MEMBER), [parts]);
  const [damage, useful, taken] = [mostOf(rows, "damage"), mostOf(rows, "useful"), mostOf(rows, "taken")];
  return (
    <>
      <section>
        <h3>What each member did</h3>
        <p className="quiet">Damage and healing also count those of its spirits, minions and pet. Healing is only what somebody had lost.</p>
        <table className="members">
          <thead>
            <tr>
              <th>Member</th>
              <th>Damage</th>
              <th className="number">Of all</th>
              <th className="number">A second</th>
              <th>Healing</th>
              <th className="number">A second</th>
              <th>Damage taken</th>
              <th className="number">By degeneration</th>
              <th className="number">Skills a minute</th>
              <th className="number">Attacks a minute</th>
              <th className="number">Killed foes</th>
              <th className="number">Interrupted foes</th>
              <th className="number">Knocked down foes</th>
              <th className="number">Deaths</th>
              <th className="number">Alive in fights</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((it) => (
              <tr key={it.key}>
                <td>
                  <button type="button" className="plain" onClick={() => look(it.of.member)}>
                    {team.members[it.of.member]?.name}
                  </button>
                </td>
                <BarCell it={it} of="damage" most={damage} />
                <Cell it={it} of="share" show={percent} />
                <Cell it={it} of="each_second" show={tenths} />
                <BarCell it={it} of="useful" most={useful} />
                <Cell it={it} of="healing_each_second" show={tenths} />
                <BarCell it={it} of="taken" most={taken} />
                <Cell it={it} of="worn_down" />
                <Cell it={it} of="skills_each_minute" show={tenths} />
                <Cell it={it} of="attacks_each_minute" show={tenths} />
                <Cell it={it} of="kills" show={tenths} />
                <Cell it={it} of="interrupts" show={tenths} />
                <Cell it={it} of="knock_downs" show={tenths} />
                <Cell it={it} of="deaths" show={tenths} />
                <Cell it={it} of="alive" show={percent} />
              </tr>
            ))}
          </tbody>
        </table>
      </section>
      <Course part={parts[0]!} of={ofRun(parts, first)} />
      {parts.length > 1 ? (
        <p className="quiet">Choose a run above to see each of its fights.</p>
      ) : (
        fight === null && <EachFight run={parts[0]!.run} lookAt={lookAt} />
      )}
    </>
  );
}

/** Only one run can be shown over time. It is the first one until another one is chosen. */
const ofRun = (parts: Part[], first: number) => (parts.length > 1 ? ` in ${capitalRun(parts[0]!.run, first).toLowerCase()}` : "");

/** At most so many places on the axis of time. */
const MOST_STEPS = 240;

function Course({ part, of }: { part: Part; of: string }) {
  const { run, told, fights } = part;
  const isOne = fights.length === 1;
  const from = isOne ? fights[0]!.from : 0;
  const to = isOne ? fights[0]!.to : run.seconds * 1_000;
  const lines = useMemo(() => {
    const step = Math.max(1, Math.ceil((to - from) / 1_000 / MOST_STEPS));
    const inSteps = (all: { t: number; points: number }[]) => {
      const seconds = eachSecond(all, from, to);
      const steps = Array.from({ length: Math.ceil(seconds.length / step) }, (_, at) => seconds.slice(at * step, (at + 1) * step));
      return steps.map((it) => it.reduce((sum, own) => sum + own, 0) / it.length);
    };
    const heals = told.heals.filter((it) => it.to.is === "member").map((it) => ({ t: it.t, points: it.useful }));
    const all = [
      { name: "Damage done", values: inSteps(told.blows.filter((it) => it.by.is === "member")) },
      { name: "Healed", values: inSteps(heals) },
      { name: "Damage taken", values: inSteps(told.blows.filter((it) => it.isOnMember)) },
    ];
    return { step, all };
  }, [part]);
  const health = run.looks.health.slice(Math.floor(from / run.looks.every), Math.ceil(to / run.looks.every) + 1);
  const wanted = Math.max(1, Math.ceil(health.length / MOST_STEPS));
  const means = health.filter((_, at) => at % wanted === 0).map((all) => all.reduce((sum, it) => sum + it, 0) / Math.max(1, all.length));
  return (
    <section>
      <h3>Over time{of}</h3>
      <Lines label="Points in a second" lines={lines.all} from={from} every={lines.step * 1_000} />
      <Lines label="Mean health of the party in percent" lines={[{ name: "Health", values: means }]} from={from} every={run.looks.every * wanted} most={100} height={130} />
    </section>
  );
}

function EachFight({ run, lookAt }: { run: Run; lookAt: (fight: number) => void }) {
  const seconds = (it: Fight) => Math.max(1, (it.to - it.from) / 1_000);
  const most = {
    dealt: Math.max(1, ...run.fights.map((it) => it.dealt / seconds(it))),
    taken: Math.max(1, ...run.fights.map((it) => it.taken / seconds(it))),
  };
  return (
    <section>
      <h3>Each fight</h3>
      <p className="quiet">Choose a time to see everything on this page for that fight alone.</p>
      <div className="tall">
        <table className="fights">
          <thead>
            <tr>
              <th>From</th>
              <th className="number">Seconds</th>
              <th>Killed</th>
              <th>Damage a second</th>
              <th>Damage taken a second</th>
              <th className="number">Skills used</th>
              <th className="number">Deaths</th>
            </tr>
          </thead>
          <tbody>
            {run.fights.map((it, at) => (
              <tr key={at}>
                <td>
                  <button type="button" className="plain" onClick={() => lookAt(at)}>
                    {clock(it.from)}
                  </button>
                </td>
                <td className="number">{Math.round(seconds(it))}</td>
                <td>{capital(listOf(it.killed))}</td>
                <td>
                  <Amount value={it.dealt / seconds(it)} most={most.dealt} text={number(it.dealt / seconds(it))} />
                </td>
                <td>
                  <Amount value={it.taken / seconds(it)} most={most.taken} text={number(it.taken / seconds(it))} />
                </td>
                <td className="number">{it.used.length}</td>
                <td className="number">{it.deaths.length || ""}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

interface Column {
  key: string;
  name: string;
}

/** Each effect on each of some, darker the longer it was there. */
function Matrix(props: { game: Game; team: Team; rows: EffectRow[]; all: EffectRow[]; columns: Column[]; together: string }) {
  const { game, team, rows, all, columns, together } = props;
  const [some, more] = useSome(all.toSorted(byMost("up")));
  const own = new Map(rows.map((it) => [it.key, it]));
  const cell = (key: string, it: EffectRow | undefined, name: string) => {
    const up = it?.mean.up ?? 0;
    if (!it || up < 0.5) return <td key={key} className="heat" />;
    const card = () => (
      <div className="card">
        <h4>
          {nameOfEffect(game, it.of)} on {name}
        </h4>
        <p>
          {words(it, "up", percent)} of the time, {count(it.mean.times ?? 0, "time")}, {tenths(it.mean.lasted ?? 0)} s each
        </p>
        <p className="quiet">From {sourcesOf(game, team, it.of)}</p>
      </div>
    );
    return (
      <td key={key} className={`heat ${it.of.isFriendly ? "" : "bad"}`} data-dark={up > 55} style={{ "--part": `${Math.round(up)}%` }} {...hint(card)}>
        {Math.round(up)}
      </td>
    );
  };
  if (all.length === 0) return <p className="quiet">Nothing.</p>;
  return (
    <>
      <table className="matrix">
        <thead>
          <tr>
            <th>Effect</th>
            <th>Kind</th>
            <th className="number">{together}</th>
            {columns.map((it) => (
              <th key={it.key} className="number">
                {it.name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {some.map((it) => {
            const what = it.key.slice("all ".length);
            return (
              <tr key={it.key}>
                <td>{it.of.condition ? <b>{it.of.condition}</b> : <SkillName game={game} id={it.of.skill} none="Something" />}</td>
                <td className="quiet">{kindOfEffect(game, it.of)}</td>
                {cell("all", it, together.toLowerCase())}
                {columns.map((column) => cell(column.key, own.get(`${column.key} ${what}`), column.name))}
              </tr>
            );
          })}
        </tbody>
      </table>
      {more}
    </>
  );
}

const MOST_KINDS = 9;

function Effects({ game, team, parts, who }: About) {
  const read = (of: "member" | "foe", each: boolean, by: number | null = null) =>
    across(parts.map((it) => effects(it, of, each, by)), EMPTY_EFFECT, joinEffects);
  const { members, party, kinds, all, columns } = useMemo(() => {
    const kinds = read("foe", true, who);
    const seen = across(parts.map(foes), EMPTY_FOE).sort(byMost("all"));
    const columns = seen.slice(0, MOST_KINDS).map((it) => ({ key: it.key, name: it.of.foe.name }));
    return { members: read("member", true), party: read("member", false), kinds, all: read("foe", false, who), columns };
  }, [parts, who]);
  const name = who === null ? "the party" : team.members[who]!.hero === null ? "you" : team.members[who]!.name;
  const on = members.filter((it) => it.of.on?.member === who);
  const isGood = (it: EffectRow) => it.of.isFriendly;
  const isBad = (it: EffectRow) => !it.of.isFriendly;
  const everybody = team.members.map((it, at) => ({ key: `member ${at}`, name: it.name }));
  return (
    <>
      {who === null ? (
        <>
          <section>
            <h3>What the party put on itself</h3>
            <p className="quiet">Percent of the time in fights in which somebody had it and was alive.</p>
            <Matrix game={game} team={team} rows={members} all={party.filter(isGood)} columns={everybody} together="Party" />
          </section>
          <section>
            <h3>What foes and the ground put on the party</h3>
            <Matrix game={game} team={team} rows={members} all={party.filter(isBad)} columns={everybody} together="Party" />
          </section>
        </>
      ) : (
        <>
          <section>
            <h3>What {name} had on from the party</h3>
            <EffectList game={game} team={team} rows={on.filter(isGood)} none="Nothing." />
          </section>
          <section>
            <h3>What foes and the ground put on {name}</h3>
            <EffectList game={game} team={team} rows={on.filter(isBad)} none="Nothing." />
          </section>
        </>
      )}
      <section>
        <h3>What {name} put on foes</h3>
        <p className="quiet">Percent of the time in which such foes had noticed the party and lived{columns.length === MOST_KINDS && ", for the most frequent kinds"}.</p>
        <Matrix game={game} team={team} rows={kinds} all={all.filter(isBad)} columns={columns} together="All foes" />
      </section>
      <section>
        <h3>What foes had on from each other</h3>
        <p className="quiet">Also from foes that are enemies of each other, and from the ground.</p>
        <Matrix game={game} team={team} rows={who === null ? kinds : read("foe", true)} all={(who === null ? all : read("foe", false)).filter(isGood)} columns={columns} together="All foes" />
      </section>
    </>
  );
}

/** What members did to somebody or got from somebody: a number for each member, darker the higher it is. */
function Grid<M>(props: {
  team: Team;
  heads: string[];
  all: Mean<M, "points">[];
  /** In which row somebody belongs, what stands in front of it, and which member it is about. */
  row: (of: M) => { key: string; cells: ReactNode[]; member: number };
}) {
  const { team, heads, all, row } = props;
  const rows = new Map<string, { cells: ReactNode[]; points: number; of: Map<number, Mean<M, "points">> }>();
  for (const it of all) {
    const { key, cells, member } = row(it.of);
    const own = rows.get(key) ?? { cells, points: 0, of: new Map<number, Mean<M, "points">>() };
    own.points += it.mean.points ?? 0;
    own.of.set(member, it);
    rows.set(key, own);
  }
  const sorted = [...rows].filter(([, it]) => it.points >= 0.5).sort(([, a], [, b]) => b.points - a.points);
  const [some, more] = useSome(sorted);
  const most = mostOf(all, "points");
  const highest = Math.max(1, ...sorted.map(([, it]) => it.points));
  if (sorted.length === 0) return <p className="quiet">None.</p>;
  return (
    <>
      <table className="matrix">
        <thead>
          <tr>
            {heads.map((it) => (
              <th key={it}>{it}</th>
            ))}
            <th>Together</th>
            {team.members.map((it) => (
              <th key={it.name} className="number">
                {it.name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {some.map(([key, { cells, points, of }]) => (
            <tr key={key}>
              {cells.map((it, at) => (
                <td key={at}>{it}</td>
              ))}
              <td>
                <Amount value={points} most={highest} text={number(points)} />
              </td>
              {team.members.map((_, member) => {
                const own = of.get(member);
                const part = (100 * (own?.mean.points ?? 0)) / most;
                return (
                  <td key={member} className="heat" data-dark={part > 55} style={{ "--part": `${Math.round(part)}%` }}>
                    {own && words(own, "points")}
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
      {more}
    </>
  );
}

function Damage({ game, team, parts, who }: About) {
  const { bySkill, onFoes, taken } = useMemo(() => {
    const isOurs = (it: Owner) => (who === null ? it.is === "member" : it.member === who);
    const between = (bySkill: boolean) => across(parts.map((it) => damageBetween(it, bySkill)), EMPTY_POINTS);
    return {
      bySkill: across(parts.map(damageBySkill), EMPTY_DAMAGE).filter((it) => isOurs(it.of.by)).sort(byMost("points")),
      onFoes: between(false).filter((it) => isOurs(it.of.by)).sort(byMost("points")),
      taken: across(parts.map((it) => damageBetween(it, true, true)), EMPTY_POINTS).filter((it) => isOurs(it.of.to)).sort(byMost("points")),
    };
  }, [parts, who]);
  const [skills, moreSkills] = useSome(bySkill);
  const [blows, moreBlows] = useSome(taken);
  const [targets, moreTargets] = useSome(onFoes);
  const all = bySkill.reduce((sum, it) => sum + (it.mean.points ?? 0), 0);
  return (
    <>
      <section>
        <h3>Damage to foes, by skill</h3>
        <p className="quiet">Degeneration is what conditions and hexes took bit by bit. Too much is what a hit did beyond the health that was left.</p>
        <table className="each">
          <thead>
            <tr>
              {who === null && <th>Member</th>}
              <th>Skill</th>
              <th>Damage</th>
              <th className="number">Of it</th>
              <th className="number">Hits</th>
              <th className="number">Each hit</th>
              <th className="number">Highest</th>
              <th className="number">Critical</th>
              <th className="number">Degeneration</th>
              <th className="number">Too much</th>
            </tr>
          </thead>
          <tbody>
            {skills.map((it) => (
              <tr key={it.key}>
                {who === null && <td>{nameOf(team, it.of.by)}</td>}
                <td>
                  <SkillName game={game} id={it.of.skill} none="Attacks" />
                </td>
                <BarCell it={it} of="points" most={mostOf(bySkill, "points")} />
                <td className="number">{percent((100 * (it.mean.points ?? 0)) / Math.max(1, all))}</td>
                <Cell it={it} of="hits" />
                <Cell it={it} of="each" />
                <Cell it={it} of="highest" />
                <Cell it={it} of="critical" show={percent} />
                <Cell it={it} of="arrows" />
                <Cell it={it} of="more" />
              </tr>
            ))}
          </tbody>
        </table>
        {moreSkills}
      </section>
      <section>
        <h3>Damage to each kind of foe</h3>
        {who === null ? (
          <Grid team={team} heads={["Foe"]} all={onFoes} row={({ by, to }) => ({ key: to.key, cells: [to.name], member: by.member })} />
        ) : (
        <table className="each">
          <thead>
            <tr>
              <th>Foe</th>
              <th>Damage</th>
              <th className="number">Hits</th>
            </tr>
          </thead>
          <tbody>
            {targets.map((it) => (
              <tr key={it.key}>
                <td>{it.of.to.name}</td>
                <BarCell it={it} of="points" most={mostOf(onFoes, "points")} />
                <Cell it={it} of="hits" />
              </tr>
            ))}
          </tbody>
        </table>
        )}
        {who !== null && moreTargets}
      </section>
      <section>
        <h3>Damage taken</h3>
        {who === null ? (
          <Grid
            team={team}
            heads={["Foe", "Skill"]}
            all={taken}
            row={({ by, to, skill }) => ({
              key: `${by.key} ${skill}`,
              cells: [by.name, <SkillName key="skill" game={game} id={skill} none="Attacks" />],
              member: to.member,
            })}
          />
        ) : taken.length === 0 ? (
          <p className="quiet">None.</p>
        ) : (
          <table className="each">
            <thead>
              <tr>
                <th>Foe</th>
                <th>Skill</th>
                <th>Damage</th>
                <th className="number">Hits</th>
              </tr>
            </thead>
            <tbody>
              {blows.map((it) => (
                <tr key={it.key}>
                  <td>{it.of.by.name}</td>
                  <td>
                    <SkillName game={game} id={it.of.skill} none="Attacks" />
                  </td>
                  <BarCell it={it} of="points" most={mostOf(taken, "points")} />
                  <Cell it={it} of="hits" />
                </tr>
              ))}
            </tbody>
          </table>
        )}
        {who !== null && moreBlows}
      </section>
    </>
  );
}

function Healing({ game, team, parts, who }: About) {
  const { bySkill, between } = useMemo(() => {
    const isOurs = (it: Owner) => (who === null ? it.is === "member" : it.member === who);
    return {
      bySkill: across(parts.map(healingBySkill), EMPTY_HEALING).filter((it) => isOurs(it.of.by)).sort(byMost("useful")),
      between: across(parts.map(healingBetween), EMPTY_HEALED),
    };
  }, [parts, who]);
  const [skills, more] = useSome(bySkill);
  const healed = between.filter((it) => it.of.to.is === "member" && it.of.by.is === "member" && (it.mean.points ?? 0) >= 0.5);
  return (
    <>
      <section>
        <h3>Healing, by skill</h3>
        <p className="quiet">Also stolen health. The bars are what somebody had lost. The rest was too much, because nobody can have more than all.</p>
        <table className="each">
          <thead>
            <tr>
              {who === null && <th>Member</th>}
              <th>Skill</th>
              <th>Useful</th>
              <th className="number">Too much</th>
              <th className="number">Times</th>
              <th className="number">By regeneration</th>
            </tr>
          </thead>
          <tbody>
            {skills.map((it) => (
              <tr key={it.key}>
                {who === null && <td>{nameOf(team, it.of.by)}</td>}
                <td>
                  <SkillName game={game} id={it.of.skill} none="Without a skill" />
                </td>
                <BarCell it={it} of="useful" most={mostOf(bySkill, "useful")} />
                <Cell it={it} of="needless" show={percent} />
                <Cell it={it} of="times" />
                <Cell it={it} of="arrows" />
              </tr>
            ))}
          </tbody>
        </table>
        {more}
      </section>
      <section>
        <h3>Who healed whom</h3>
        <Grid
          team={team}
          heads={["Healed by"]}
          all={healed}
          row={({ by, to }) => ({ key: by.key, cells: [nameOf(team, by)], member: to.member })}
        />
      </section>
    </>
  );
}

function Energy({ game, team, parts, who, first }: About & { first: number }) {
  const rows = useMemo(() => across(parts.map(energyBySkill), EMPTY_ENERGY), [parts]);
  const members = who === null ? team.members.map((_, at) => at) : [who];
  const { run, fights } = parts[0]!;
  const course = (member: number) => {
    const { looks, seconds } = run;
    const [from, to] = fights.length === 1 ? [fights[0]!.from, fights[0]!.to] : [0, seconds * 1_000];
    const all = looks.energy.slice(Math.floor(from / looks.every), Math.ceil(to / looks.every) + 1).map((it) => it[member] ?? 0);
    const step = Math.max(1, Math.ceil(all.length / MOST_STEPS));
    return { from, every: looks.every * step, values: all.filter((_, at) => at % step === 0) };
  };
  return (
    <>
      <section>
        <h3>Energy over time{ofRun(parts, first)}</h3>
        <div className={who === null ? "many" : ""}>
          {members.map((member) => {
            const { from, every, values } = course(member);
            const { name } = team.members[member]!;
            const most = run.members[member]?.most_energy;
            return <Lines key={member} label={name} lines={[{ name: "Energy", values }]} from={from} every={every} most={most} height={who === null ? 150 : 190} />;
          })}
        </div>
      </section>
      <section>
        <h3>Where energy came from, and what it was used for</h3>
        <p className="quiet">Regeneration without a skill is what everybody has. Energy at once without a skill comes from weapons, runes or Soul Reaping.</p>
        <table className="each">
          <thead>
            <tr>
              {who === null && <th>Member</th>}
              <th>Skill</th>
              <th>Paid</th>
              <th>Got at once</th>
              <th>Got by regeneration</th>
              <th className="number">In the end</th>
            </tr>
          </thead>
          <tbody>
            {rows
              .filter((it) => members.includes(it.of.member))
              .sort((a, b) => a.of.member - b.of.member || (b.mean.balance ?? 0) - (a.mean.balance ?? 0))
              .map((it, at, all) => {
                const isFirst = all[at - 1]?.of.member !== it.of.member;
                return (
                  <tr key={it.key}>
                    {who === null && <td>{isFirst && team.members[it.of.member]?.name}</td>}
                    <td>
                      <SkillName game={game} id={it.of.skill} none="Without a skill" from={it.of.by.member === it.of.member ? null : nameOf(team, it.of.by)} />
                    </td>
                    <BarCell it={it} of="paid" most={mostOf(rows, "paid")} />
                    <BarCell it={it} of="at_once" most={mostOf(rows, "at_once")} />
                    <BarCell it={it} of="arrows" most={mostOf(rows, "arrows")} />
                    <Cell it={it} of="balance" show={(value) => (value > 0 ? `+${number(value)}` : number(value))} />
                  </tr>
                );
              })}
          </tbody>
        </table>
      </section>
    </>
  );
}

/** Milliseconds before a death that are shown. */
const BEFORE = 15_000;

interface DeathIn {
  part: Part;
  death: Death;
}

const howIt = (game: Game, skill: number) => (skill === 0 ? "an attack" : game.skillName(skill));

function Deaths({ game, team, parts, who, first }: About & { first: number }) {
  const all = useMemo(() => parts.flatMap((part) => part.fights.flatMap((it) => it.deaths).map((death): DeathIn => ({ part, death }))), [parts]);
  const deaths = all.filter((it) => who === null || it.death.member === who);
  const [open, setOpen] = useState<Death | null>(deaths[0]?.death ?? null);
  const [some, more] = useSome(deaths);
  if (deaths.length === 0) {
    return (
      <section>
        <h3>{who === null ? "Nobody died" : `${team.members[who]!.name} never died`}</h3>
      </section>
    );
  }
  const causes = new Map<string, { by: string; skill: number; times: number }>();
  for (const { death } of deaths) {
    const by = death.by ?? "Degeneration";
    const key = `${by} ${death.skill}`;
    const own = causes.get(key) ?? { by, skill: death.by ? death.skill : -1, times: 0 };
    own.times += 1;
    causes.set(key, own);
  }
  const columns = parts.length > 1 ? 5 : 4;
  return (
    <>
      <section>
        <h3>What killed members of the party</h3>
        <table className="each">
          <thead>
            <tr>
              <th>By</th>
              <th>With</th>
              <th>Deaths{parts.length > 1 && " in all runs together"}</th>
            </tr>
          </thead>
          <tbody>
            {[...causes]
              .sort(([, a], [, b]) => b.times - a.times)
              .map(([key, { by, skill, times }]) => (
                <tr key={key}>
                  <td>{by}</td>
                  <td>{skill >= 0 && <SkillName game={game} id={skill} none="Attacks" />}</td>
                  <td>
                    <Amount value={times} most={deaths.length} text={number(times)} />
                  </td>
                </tr>
              ))}
          </tbody>
        </table>
      </section>
      <section>
        <h3>{count(deaths.length, "death")}</h3>
        <p className="quiet">Choose a time to see the last hits, the health in the seconds before, and what was on the member.</p>
        <table className="members">
          <thead>
            <tr>
              <th>At</th>
              {parts.length > 1 && <th>Run</th>}
              <th>Member</th>
              <th>Killed by</th>
              <th>With</th>
            </tr>
          </thead>
          {some.map((it, at) => {
            const { part, death } = it;
            const isOpen = open === death;
            return (
              <tbody key={at}>
                <tr className={isOpen ? "shown" : ""}>
                  <td>
                    <button type="button" className="plain" aria-expanded={isOpen} onClick={() => setOpen(isOpen ? null : death)}>
                      {clock(death.t)}
                    </button>
                  </td>
                  {parts.length > 1 && <td>{capitalRun(part.run, first)}</td>}
                  <td>{team.members[death.member]?.name}</td>
                  <td>{death.by ?? "Degeneration"}</td>
                  <td>{death.by && <SkillName game={game} id={death.skill} none="Attack" />}</td>
                </tr>
                {isOpen && (
                  <tr className="more">
                    <td colSpan={columns}>
                      <LastSeconds game={game} {...it} />
                    </td>
                  </tr>
                )}
              </tbody>
            );
          })}
        </table>
        {more}
      </section>
    </>
  );
}

function LastSeconds({ game, part, death }: DeathIn & { game: Game }) {
  const { looks } = part.run;
  const from = Math.max(0, death.t - BEFORE);
  const health = looks.health.slice(Math.floor(from / looks.every), Math.ceil(death.t / looks.every) + 1);
  const had = part.told.on.filter((it) => it.on.member === death.member && it.from <= death.t && it.to >= death.t - 200);
  const names = (isBad: boolean) => {
    const own = had.filter((it) => isOfFoes(it.by) === isBad).map((it) => nameOfEffect(game, it));
    return [...new Set(own)].join(", ") || "nothing";
  };
  return (
    <div className="last-seconds">
      <Lines
        label="Health in percent"
        lines={[{ name: "Health", values: health.map((it) => it[death.member] ?? 0) }]}
        from={Math.floor(from / looks.every) * looks.every}
        every={looks.every}
        most={100}
        height={150}
      />
      {death.hits.length === 0 ? (
        <p className="quiet">No hit came before it. Degeneration of health did it.</p>
      ) : (
        <table className="each">
          <thead>
            <tr>
              <th className="number">Seconds before</th>
              <th className="number">Lost</th>
              <th>By</th>
            </tr>
          </thead>
          <tbody>
            {death.hits.map((hit, index) => (
              <tr key={index}>
                <td className="number">{tenths(hit.before / 1_000)}</td>
                <td className="number">{number(hit.points)}</td>
                <td>
                  {hit.by} with {howIt(game, hit.skill)}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <p>
        <b>From foes and the ground it had:</b> {names(true)}
      </p>
      <p>
        <b>From the party it had:</b> {names(false)}
      </p>
    </div>
  );
}

function Foes({ game, team, parts }: About) {
  const [open, setOpen] = useState<string | null>(null);
  const { rows, skills, on } = useMemo(
    () => ({
      rows: across(parts.map(foes), EMPTY_FOE).sort(byMost("to_party")),
      skills: across(parts.map(damageBySkill), EMPTY_DAMAGE),
      on: across(parts.map((it) => effects(it, "foe", true)), EMPTY_EFFECT, joinEffects),
    }),
    [parts],
  );
  const used = (key: string) => {
    const all = new Map<number, number>();
    for (const part of parts) {
      for (const it of part.told.uses) {
        if (it.by.key === key && it.end === "done" && part.has(it.from)) all.set(it.skill, (all.get(it.skill) ?? 0) + 1 / parts.length);
      }
    }
    return all;
  };
  return (
    <section>
      <h3>Each kind of foe</h3>
      <p className="quiet">Damage also counts degeneration. Choose a name to see its skills, and what was on it.</p>
      <table className="members">
        <thead>
          <tr>
            <th>Foe</th>
            <th className="number">Level</th>
            <th className="number">Killed</th>
            <th className="number">By other foes</th>
            <th className="number">Seconds until dead</th>
            <th>Damage to the party</th>
            <th className="number">To its spirits, minions and allies</th>
            <th>Damage taken</th>
            <th className="number">Skills used</th>
            <th className="number">Interrupted</th>
            <th className="number">Knocked down</th>
            <th className="number">Members killed</th>
          </tr>
        </thead>
        {rows.map((it) => (
          <tbody key={it.key}>
            <tr className={open === it.key ? "shown" : ""}>
              <td>
                <button type="button" className="plain" aria-expanded={open === it.key} onClick={() => setOpen(open === it.key ? null : it.key)}>
                  {it.of.foe.name}
                </button>
              </td>
              <td className="number">{it.of.level}</td>
              <td className="number whole">
                {tenths(it.mean.killed ?? 0)} of {tenths(it.mean.all ?? 0)}
              </td>
              <Cell it={it} of="by_foes" show={tenths} />
              <Cell it={it} of="lived" show={tenths} />
              <BarCell it={it} of="to_party" most={mostOf(rows, "to_party")} />
              <Cell it={it} of="to_others" />
              <BarCell it={it} of="taken" most={mostOf(rows, "taken")} />
              <Cell it={it} of="used" />
              <Cell it={it} of="interrupted" show={tenths} />
              <Cell it={it} of="knocked_down" show={tenths} />
              <Cell it={it} of="kills" show={tenths} />
            </tr>
            {open === it.key && (
              <tr className="more">
                <td colSpan={12}>
                  <FoeSkills game={game} rows={skills.filter((own) => own.of.by.key === it.key)} used={used(it.key)} />
                  <h4>What was on it from the party</h4>
                  <EffectList game={game} team={team} rows={on.filter((own) => own.of.on?.key === it.key && !own.of.isFriendly)} none="Nothing." />
                </td>
              </tr>
            )}
          </tbody>
        ))}
      </table>
    </section>
  );
}

function FoeSkills(props: { game: Game; rows: Mean<{ skill: number }, keyof typeof EMPTY_DAMAGE>[]; used: Map<number, number> }) {
  const { game, rows, used } = props;
  const ids = [...new Set([...rows.map((it) => it.of.skill), ...used.keys()])];
  const all = ids.map((id) => ({ id, times: used.get(id) ?? 0, own: rows.find((it) => it.of.skill === id) }));
  all.sort((a, b) => (b.own?.mean.points ?? 0) - (a.own?.mean.points ?? 0) || b.times - a.times);
  return (
    <table className="each">
      <thead>
        <tr>
          <th>Skill</th>
          <th className="number">Used</th>
          <th>Damage</th>
          <th className="number">Hits</th>
          <th className="number">Each hit</th>
          <th className="number">Highest</th>
        </tr>
      </thead>
      <tbody>
        {all.map(({ id, times, own }) => (
          <tr key={id}>
            <td>
              <SkillName game={game} id={id} none="Attacks" />
            </td>
            <td className="number">{times > 0 ? tenths(times) : ""}</td>
            {own ? <BarCell it={own} of="points" most={mostOf(rows, "points")} /> : <td />}
            {own ? <Cell it={own} of="hits" /> : <td />}
            {own ? <Cell it={own} of="each" /> : <td />}
            {own ? <Cell it={own} of="highest" /> : <td />}
          </tr>
        ))}
      </tbody>
    </table>
  );
}
