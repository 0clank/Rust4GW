// The statistics of some runs: how they ended, what stands out, who did what, and each fight.

import { useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { Details, type Tab } from "./details";
import { Ground } from "./ground";
import { capital, type Game } from "./numbers";
import {
  capitalRun,
  clock,
  count,
  damageBy,
  damageOf,
  deathsIn,
  endOf,
  findings,
  healingBy,
  isKilledByFoes,
  isSuccess,
  lengthOf,
  listOf,
  number,
  secondsInFights,
  tenths,
  type Death,
  type Fight,
  type Mission,
  type OfSet,
  type OfSkill,
  type Run,
} from "./runs";
import type { Session } from "./simulation";
import type { Member, Team } from "./team";
import { Amount, hint, SkillPicture } from "./ui";
import { wordsOfSet } from "./words";

/** What the page with the details begins with. */
interface Wanted {
  tab: Tab;
  who: number | null;
  /** Of the run, or nothing for all of them. */
  seed: number | null;
}

interface Shown {
  game: Game;
  team: Team;
  run: Run;
}

export function Results(props: {
  game: Game;
  session: Session;
  open: (team: Team) => void;
  share: (session: Session) => void;
}) {
  const { game, session, open, share } = props;
  const [details, setDetails] = useState<Wanted | null>(null);
  /** Where the page was before the details, to come back to it. */
  const scrolled = useRef(0);
  const detail = (wanted: Wanted) => {
    scrolled.current = scrollY;
    setDetails(wanted);
  };
  useLayoutEffect(() => {
    if (!details && scrolled.current > 0) scrollTo(0, scrolled.current);
  }, [details]);
  const { runs, team, map, ground } = session;
  const [seed, setSeed] = useState<number | null>(null);
  // The first run that failed tells more than one that went well
  const run = runs.find((it) => it.seed === seed) ?? runs.find((it) => !isSuccess(it)) ?? runs[0]!;
  const found = useMemo(() => findings(game, team, run), [game, team, run]);
  const cleared = runs.filter(isSuccess).length;
  const shown = { game, team, run };
  const [did, didNot] = run.mission ? ["won", "did not win"] : ["cleared", "did not clear"];
  const headline =
    runs.length === 1
      ? `${team.name} ${cleared === 1 ? did : didNot} ${map}`
      : `${team.name} ${did} ${map} in ${cleared === runs.length ? `all ${runs.length}` : `${cleared} of ${runs.length}`} runs`;

  if (details) return <Details game={game} session={session} {...details} close={() => setDetails(null)} />;
  return (
    <div class="results">
      <div class="line">
        <h2 class={cleared === runs.length ? "good" : cleared === 0 ? "bad" : ""}>{headline}</h2>
        <div class="tools">
          <button type="button" class="act" onClick={() => detail({ tab: "party", who: null, seed: runs.length > 1 ? seed : null })}>
            Everything in detail
          </button>
          <button type="button" onClick={() => share(session)}>
            Copy link to this simulation
          </button>
          <button type="button" onClick={() => open(team)}>
            Go back to this team
          </button>
        </div>
      </div>
      <section>
        <table class="runs">
          <caption class="unseen">All runs</caption>
          <thead>
            <tr>
              <th>Run</th>
              <th>End</th>
              <th class="number">Time</th>
              <th class="number">In fights</th>
              <th class="number">Killed</th>
              <th class="number">Alive</th>
              <th class="number">Deaths</th>
              <th class="number">Back at a shrine</th>
            </tr>
          </thead>
          <tbody>
            {runs.map((it) => (
              <tr key={it.seed} class={it === run ? "shown" : ""}>
                <td>
                  <button type="button" class="plain" aria-pressed={it === run} onClick={() => setSeed(it.seed)}>
                    {capitalRun(it, session.first)}
                  </button>
                </td>
                <td>{endOf(it)}</td>
                <td class="number">{clock(lengthOf(it) * 1_000)}</td>
                <td class="number">{clock(secondsInFights(it) * 1_000)}</td>
                <td class="number">{it.killed}</td>
                <td class="number">{it.left}</td>
                <td class="number">{deathsIn(it)}</td>
                <td class="number">{it.shrines.length}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
      <section class="findings">
        <h3>What stands out{runs.length > 1 && ` in ${capitalRun(run, session.first).toLowerCase()}`}</h3>
        <ul>
          {found.map((it) => (
            <li key={it.text} class={it.is}>
              <span class="unseen">{{ bad: "Bad: ", fair: "Could be better: ", good: "Good: " }[it.is]}</span>
              {it.text}
            </li>
          ))}
        </ul>
      </section>
      {run.mission && <Course mission={run.mission} />}
      {ground && <Ground key={run.seed} game={game} team={team} ground={ground} run={run} />}
      <Members {...shown} detail={(tab, who) => detail({ tab, who, seed: run.seed })} />
      <Fights {...shown} />
      <Foes {...shown} />
      <NotSimulated session={session} />
    </div>
  );
}

/** The goals of a mission, and what happened in it when. */
function Course({ mission }: { mission: Mission }) {
  const { goals, steps } = mission;
  return (
    <section class="course">
      <h3>How the mission went</h3>
      <div>
        <table>
          <thead>
            <tr>
              <th>Goal</th>
              <th class="number">Reached</th>
            </tr>
          </thead>
          <tbody>
            {goals.map((it) => (
              <tr key={it.name}>
                <td>{it.name}</td>
                <td class="number">{it.reached === null ? "Not reached" : clock(it.reached * 1_000)}</td>
              </tr>
            ))}
          </tbody>
        </table>
        <table>
          <thead>
            <tr>
              <th>What happened</th>
              <th class="number">Time</th>
            </tr>
          </thead>
          <tbody>
            {steps.map((it) => (
              <tr key={it.name}>
                <td>{capital(it.name)}</td>
                <td class="number">{clock(it.at * 1_000)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

const perSecond = (value: number, seconds: number) => (seconds > 0 ? value / seconds : 0);

function Members({ game, team, run, detail }: Shown & { detail: (tab: Tab, who: number) => void }) {
  const [open, setOpen] = useState<number | null>(null);
  const seconds = secondsInFights(run);
  const rows = run.members.map((own, at) => ({ own, at, damage: damageBy(own), healing: healingBy(own) }));
  const most = {
    damage: Math.max(1, ...rows.map((it) => it.damage)),
    healing: Math.max(1, ...rows.map((it) => it.healing)),
    taken: Math.max(1, ...rows.map((it) => it.own.taken)),
  };
  return (
    <section>
      <h3>What each member did</h3>
      <p class="quiet">Damage also counts that of its spirits, minions and hexes. Choose a name to see each skill.</p>
      <table class="members">
        <thead>
          <tr>
            <th>Member</th>
            <th>Damage</th>
            <th class="number">A second in fights</th>
            <th>Healing</th>
            <th>Damage taken</th>
            <th class="number">Deaths</th>
            <th class="number">Mean energy</th>
            <th class="number">Without energy</th>
          </tr>
        </thead>
        {rows.map(({ own, at, damage, healing }) => (
          <tbody key={at}>
            <tr class={open === at ? "shown" : ""}>
              <td>
                <button type="button" class="plain" aria-expanded={open === at} onClick={() => setOpen(open === at ? null : at)}>
                  {team.members[at]?.name}
                </button>
              </td>
              <td>
                <Amount value={damage} most={most.damage} text={number(damage)} />
              </td>
              <td class="number">{tenths(perSecond(damage, seconds))}</td>
              <td>
                <Amount value={healing} most={most.healing} text={number(healing)} />
              </td>
              <td>
                <Amount value={own.taken} most={most.taken} text={number(own.taken)} />
              </td>
              <td class="number">{own.deaths}</td>
              <td class="number">
                {Math.round(own.mean_energy)} of {Math.round(own.most_energy)}
              </td>
              <td class="number">{Math.round(own.without_energy)}%</td>
            </tr>
            {open === at && (
              <tr class="more">
                <td colSpan={8}>
                  <p class="tools">
                    <button type="button" onClick={() => detail("skills", at)}>
                      Recharge and use of each skill
                    </button>
                    <button type="button" onClick={() => detail("rotation", at)}>
                      Rotation over time
                    </button>
                    <button type="button" onClick={() => detail("effects", at)}>
                      Buffs, hexes and conditions
                    </button>
                  </p>
                  <Skills game={game} skills={own.skills} bar={team.members[at]?.skills ?? []} seconds={seconds} />
                  <Effects game={game} effects={own.effects} />
                  <Sets member={team.members[at]} sets={own.sets} />
                </td>
              </tr>
            )}
          </tbody>
        ))}
      </table>
    </section>
  );
}

const NOTHING: OfSkill = {
  used: 0,
  failed: 0,
  hits: 0,
  damage: 0,
  worn_down: 0,
  healing: 0,
  energy_paid: 0,
  energy_got: 0,
};

/** Those of the bar in their order, also if they were never used, and then attacks and whatever else did something. */
function Skills(props: { game: Game; skills: Record<string, OfSkill>; bar: number[]; seconds: number }) {
  const { game, skills, bar, seconds } = props;
  const others = Object.keys(skills).map(Number).filter((id) => !bar.includes(id));
  const ids = [...bar.filter((id) => id !== 0), ...others];
  const rows = ids.map((id) => ({ id, own: skills[id] ?? NOTHING }));
  const damage = Math.max(1, ...rows.map((it) => damageOf(it.own)));
  const healing = Math.max(1, ...rows.map((it) => it.own.healing));
  return (
    <table class="each">
      <thead>
        <tr>
          <th>Skill</th>
          <th class="number">Used</th>
          <th class="number">A minute in fights</th>
          <th class="number">Failed</th>
          <th class="number">Hits</th>
          <th>Damage</th>
          <th>Healing</th>
          <th class="number">Energy paid</th>
          <th class="number">Energy got</th>
        </tr>
      </thead>
      <tbody>
        {rows.map(({ id, own }) => (
          <tr key={id}>
            <td class="skill">
              {id !== 0 && <SkillPicture game={game} id={id} />}
              {id === 0 ? "Attacks" : game.skillName(id)}
            </td>
            <td class="number">{id === 0 ? "" : own.used}</td>
            <td class="number">{id === 0 ? "" : tenths(perSecond(own.used * 60, seconds))}</td>
            <td class="number">{own.failed || ""}</td>
            <td class="number">{own.hits || ""}</td>
            <td>{damageOf(own) > 0 && <Amount value={damageOf(own)} most={damage} text={number(damageOf(own))} />}</td>
            <td>{own.healing > 0 && <Amount value={own.healing} most={healing} text={number(own.healing)} />}</td>
            <td class="number">{own.energy_paid ? number(own.energy_paid) : ""}</td>
            <td class="number">{own.energy_got ? number(own.energy_got) : ""}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function Sets({ member, sets }: { member: Member | undefined; sets: Record<string, OfSet> }) {
  if (!member || member.otherSets.length === 0) return null;
  return (
    <div class="effects of-sets">
      <h4>Weapon sets, in parts of the time in fights</h4>
      <ul>
        {[member, ...member.otherSets].map((set, at) => {
          const { taken, worn } = sets[at + 1] ?? { taken: 0, worn: 0 };
          return (
            <li key={at}>
              <span>
                Set {at + 1}: {wordsOfSet(set)}, taken {count(taken, "time")}
              </span>
              <Amount value={worn} most={100} text={`${worn}%`} />
            </li>
          );
        })}
      </ul>
    </div>
  );
}

const MOST_EFFECTS = 16;

function Effects({ game, effects }: { game: Game; effects: Record<string, number> }) {
  const all = Object.entries(effects).sort(([, a], [, b]) => b - a);
  if (all.length === 0) return null;
  const nameOf = (id: number) => game.consumables.get(id)?.item ?? game.skillName(id);
  return (
    <div class="effects">
      <h4>What was on it, in parts of the time in fights</h4>
      <ul>
        {all.slice(0, MOST_EFFECTS).map(([id, percent]) => (
          <li key={id}>
            <span>{nameOf(Number(id))}</span>
            <Amount value={percent} most={100} text={`${Math.round(percent)}%`} />
          </li>
        ))}
      </ul>
    </div>
  );
}

function Fights(shown: Shown) {
  const { run } = shown;
  const [open, setOpen] = useState<number | null>(null);
  const [onlyDeaths, setOnlyDeaths] = useState(false);
  const most = {
    dealt: Math.max(1, ...run.fights.map((it) => it.dealt)),
    taken: Math.max(1, ...run.fights.map((it) => it.taken)),
  };
  const rows = run.fights.map((fight, at) => ({ fight, at })).filter(({ fight }) => !onlyDeaths || fight.deaths.length > 0);
  return (
    <section>
      <div class="line">
        <h3>{count(run.fights.length, "fight")}</h3>
        {run.fights.some((it) => it.deaths.length > 0) && (
          <label class="check">
            <input type="checkbox" checked={onlyDeaths} onChange={(event) => setOnlyDeaths(event.currentTarget.checked)} />
            Only those in which somebody died
          </label>
        )}
      </div>
      <p class="quiet">Choose a time to see who used which skill, and how somebody died.</p>
      <div class="tall">
        <table class="fights">
          <thead>
            <tr>
              <th>From</th>
              <th class="number">Seconds</th>
              <th>Killed</th>
              <th>Damage</th>
              <th>Damage taken</th>
              <th class="number">Healed</th>
              <th class="number">Deaths</th>
            </tr>
          </thead>
          {rows.map(({ fight, at }) => (
            <tbody key={at}>
              <tr class={open === at ? "shown" : ""}>
                <td>
                  <button type="button" class="plain" aria-expanded={open === at} onClick={() => setOpen(open === at ? null : at)}>
                    {clock(fight.from)}
                  </button>
                </td>
                <td class="number">{Math.round((fight.to - fight.from) / 1_000)}</td>
                <td>{capital(listOf(fight.killed))}</td>
                <td>
                  <Amount value={fight.dealt} most={most.dealt} text={number(fight.dealt)} />
                </td>
                <td>
                  <Amount value={fight.taken} most={most.taken} text={number(fight.taken)} />
                </td>
                <td class="number">{number(fight.healed)}</td>
                <td class="number">{fight.deaths.length || ""}</td>
              </tr>
              {open === at && (
                <tr class="more">
                  <td colSpan={7}>
                    <Timeline {...shown} fight={fight} />
                    {fight.deaths.map((death, index) => (
                      <Died key={index} {...shown} death={death} />
                    ))}
                  </td>
                </tr>
              )}
            </tbody>
          ))}
        </table>
      </div>
    </section>
  );
}

const LANE = 30;
const NAMES = 150;
const LINE = 850;

/** Which skill each member used when, and when somebody died. */
function Timeline({ game, team, fight }: Shown & { fight: Fight }) {
  const length = Math.max(1_000, fight.to - fight.from);
  const x = (time: number) => NAMES + (LINE * Math.min(length, Math.max(0, time - fight.from))) / length;
  const height = LANE * team.members.length;
  const step = [5, 10, 15, 30, 60, 120, 300].find((it) => (length / 1_000 / it) <= 8) ?? 600;
  const ticks = Array.from({ length: Math.floor(length / 1_000 / step) + 1 }, (_, at) => at * step);
  return (
    <svg class="timeline" viewBox={`0 0 ${NAMES + LINE + 10} ${height + 22}`} role="img" aria-label="Skills used in this fight">
      {ticks.map((seconds) => {
        const at = x(fight.from + seconds * 1_000);
        return (
          <g key={seconds} class="tick">
            <path d={`M${at} 0V${height}`} />
            <text x={at} y={height + 16}>
              {seconds} s
            </text>
          </g>
        );
      })}
      {team.members.map((member, at) => (
        <text key={at} class="who" x={0} y={LANE * at + LANE / 2 + 4}>
          {member.name}
        </text>
      ))}
      {fight.used.map(([time, member, skill], index) => (
        <g
          key={index}
          class={`use of-${game.skills.get(skill)?.profession ?? "nobody"}`}
          {...hint(() => (
            <div class="card">
              <h4>{game.skillName(skill)}</h4>
              <p class="quiet">
                {team.members[member]?.name} after {tenths((time - fight.from) / 1_000)} s
              </p>
            </div>
          ))}
        >
          <rect class="reach" x={x(time) - 6} y={LANE * member} width={12} height={LANE} />
          <rect class="mark" x={x(time) - 2.5} y={LANE * member + 6} width={5} height={LANE - 12} rx={2} />
        </g>
      ))}
      {fight.deaths.map((death, index) => (
        <path
          key={index}
          class="death"
          d={`M${x(death.t) - 6} ${LANE * death.member + 9}l12 12m0-12l-12 12`}
          {...hint(() => (
            <p class="card">{team.members[death.member]?.name} died</p>
          ))}
        />
      ))}
    </svg>
  );
}

function Died({ game, team, death }: Shown & { death: Death }) {
  const how = (skill: number) => (skill === 0 ? "an attack" : game.skillName(skill));
  return (
    <div class="died">
      <h4>
        {team.members[death.member]?.name} died at {clock(death.t)}
        {death.by && `, killed by ${death.by} with ${how(death.skill)}`}
      </h4>
      <ul>
        {death.hits.map((hit, at) => (
          <li key={at}>
            <span class="number">{tenths(hit.before / 1_000)} s before</span>
            <span class="number">−{number(hit.points)}</span>
            <span>
              {hit.by} with {how(hit.skill)}
            </span>
          </li>
        ))}
      </ul>
      {death.hits.length === 0 && <p class="quiet">No hit came before it. Degeneration of health did it.</p>}
    </div>
  );
}

function Foes({ game, run }: Shown) {
  const [open, setOpen] = useState<string | null>(null);
  const kinds = run.kinds.map((kind, at) => {
    const all = run.foes.filter((it) => it.kind === at);
    return { ...kind, at, all: all.length, dead: all.filter((it) => it.died !== null).length, byFoes: all.filter(isKilledByFoes).length };
  });
  const most = Math.max(1, ...kinds.map((it) => it.to_party));
  const isWar = kinds.some((it) => it.byFoes > 0);
  return (
    <section>
      <h3>The foes</h3>
      <table class="members">
        <thead>
          <tr>
            <th>Foe</th>
            <th class="number">Level</th>
            <th class="number">Killed</th>
            {isWar && <th class="number">By other foes</th>}
            <th>Damage to the party</th>
            <th class="number">Members killed</th>
          </tr>
        </thead>
        {kinds
          .sort((a, b) => b.to_party - a.to_party)
          .map((kind) => {
            const key = `${kind.at}`;
            const skills = Object.entries(kind.skills)
              .filter(([, it]) => damageOf(it) + it.healing + it.used > 0)
              .sort(([, a], [, b]) => damageOf(b) - damageOf(a));
            const damage = Math.max(1, ...skills.map(([, it]) => damageOf(it)));
            return (
              <tbody key={key}>
                <tr class={open === key ? "shown" : ""}>
                  <td>
                    <button
                      type="button"
                      class="plain"
                      aria-expanded={open === key}
                      disabled={skills.length === 0}
                      onClick={() => setOpen(open === key ? null : key)}
                    >
                      {kind.name}
                    </button>
                  </td>
                  <td class="number">{kind.level}</td>
                  <td class="number">
                    {kind.dead} of {kind.all}
                  </td>
                  {isWar && <td class="number">{kind.byFoes || ""}</td>}
                  <td>
                    <Amount value={kind.to_party} most={most} text={number(kind.to_party)} />
                  </td>
                  <td class="number">{kind.kills || ""}</td>
                </tr>
                {open === key && (
                  <tr class="more">
                    <td colSpan={isWar ? 6 : 5}>
                      <table class="each">
                        <thead>
                          <tr>
                            <th>Skill</th>
                            <th class="number">Used</th>
                            <th class="number">Hits</th>
                            <th>Damage, also to spirits and minions</th>
                            <th class="number">Healing</th>
                          </tr>
                        </thead>
                        <tbody>
                          {skills.map(([id, own]) => (
                            <tr key={id}>
                              <td class="skill">{id === "0" ? "Attacks" : game.skillName(Number(id))}</td>
                              <td class="number">{own.used || ""}</td>
                              <td class="number">{own.hits || ""}</td>
                              <td>
                                <Amount value={damageOf(own)} most={damage} text={number(damageOf(own))} />
                              </td>
                              <td class="number">{own.healing ? number(own.healing) : ""}</td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </td>
                  </tr>
                )}
              </tbody>
            );
          })}
      </table>
    </section>
  );
}

function NotSimulated({ session }: { session: Session }) {
  const all = Object.entries(session.missing ?? {}).filter(([, names]) => names.length > 0);
  if (all.length === 0) return null;
  return (
    <section>
      <h3>What the simulation does not know yet</h3>
      <ul>
        {all.map(([what, names]) => (
          <li key={what}>
            {capital(what.replaceAll("_", " "))}: {names.join(", ")}
          </li>
        ))}
      </ul>
    </section>
  );
}
