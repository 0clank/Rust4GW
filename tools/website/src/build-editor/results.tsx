// The statistics of some runs side by side: how they ended, what stands out, the map, each fight, who did what, and the foes.

import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { me } from "../account/me";
import { mayMake } from "../cinema/film";
import { makeFilm } from "../cinema/make";
import { whyOf } from "../site/words";
import { Clock, useNow, usePlays } from "./clock";
import { Details, TABS, type Tab } from "./details";
import { damageInFights } from "./events";
import { Ground } from "./ground";
import { type Game } from "./numbers";
import { capital } from "../site/words";
import {
  capitalRun,
  clock as timeOf,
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
import { Amount, hint, Icon, SkillPicture } from "./ui";
import { wordsOfSet } from "./words";

/** What the page with the details begins with. */
interface Wanted {
  tab: Tab;
  who: number | null;
  /** Of the run, or nothing for all of them. */
  seed: number | null;
  fight: number | null;
}

interface Shown {
  game: Game;
  team: Team;
  run: Run;
}

/** Short names for the row of links under the result. */
const LINKS: [Tab, string][] = [
  ["party", "Party"],
  ["skills", "Skills"],
  ["rotation", "Rotation"],
  ["effects", "Buffs"],
  ["damage", "Damage"],
  ["healing", "Healing"],
  ["energy", "Energy"],
  ["deaths", "Deaths"],
  ["foes", "Foes"],
];

export function Results(props: {
  game: Game;
  session: Session;
  /** Whether its team is the one that is being edited. */
  isOpen: boolean;
  open: (team: Team) => void;
  /** How far it is, above everything else, and earlier simulations below. */
  before: ReactNode;
  after: ReactNode;
}) {
  const { game, session, isOpen, open, before, after } = props;
  const [details, setDetails] = useState<Wanted | null>(null);
  const page = useRef<HTMLElement>(null);
  /** Where the page was before the details, to come back to it. */
  const scrolled = useRef(0);
  const detail = (wanted: Partial<Wanted> & Pick<Wanted, "tab">) => {
    scrolled.current = page.current?.scrollTop ?? 0;
    setDetails({ who: null, seed: runs.length > 1 ? seed : null, fight: null, ...wanted });
  };
  useLayoutEffect(() => {
    if (!details) page.current?.scrollTo(0, scrolled.current);
  }, [details]);
  const { runs, team, map, ground } = session;
  const [seed, setSeed] = useState<number | null>(null);
  // The first run that failed tells more than one that went well
  const run = runs.find((it) => it.seed === seed) ?? runs.find((it) => !isSuccess(it)) ?? runs[0]!;
  const [chosen, setChosen] = useState<number | null>(null);
  const fight = chosen === null ? null : (run.fights[chosen] ?? null);
  const clock = useMemo(() => new Clock(run.looks.at.length * run.looks.every), [run]);
  useEffect(() => () => clock.stop(), [clock]);
  const chooseRun = (it: Run) => {
    setSeed(it.seed);
    setChosen(null);
  };
  const chooseFight = (at: number | null) => {
    setChosen(at);
    if (at !== null) clock.set(run.fights[at]!.from);
  };

  const press = useRef((_: KeyboardEvent) => {});
  press.current = (event) => {
    const { target } = event;
    const isBusy = target instanceof HTMLInputElement || target instanceof HTMLSelectElement || document.querySelector("dialog[open]");
    if (isBusy || event.ctrlKey || event.metaKey || event.altKey) return;
    if (details) {
      if (event.key === "Escape") setDetails(null);
      return;
    }
    const digit = Number(/^(?:Digit|Numpad)([1-9])$/.exec(event.code)?.[1] ?? 0);
    const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (event.key === " ") {
      // It presses what has the focus
      if (target instanceof HTMLElement && target.matches("button, summary, a")) return;
      clock.toggle();
    } else if (step !== 0 && run.fights.length > 0) {
      const from = chosen ?? (step > 0 ? -1 : run.fights.length);
      chooseFight(Math.min(run.fights.length - 1, Math.max(0, from + step)));
    } else if (runs[digit - 1]) chooseRun(runs[digit - 1]!);
    else return;
    event.preventDefault();
  };
  useEffect(() => {
    const hear = (event: KeyboardEvent) => press.current(event);
    addEventListener("keydown", hear);
    return () => removeEventListener("keydown", hear);
  }, []);

  const found = useMemo(() => findings(game, team, run), [game, team, run]);
  const cleared = runs.filter(isSuccess).length;
  const shown = { game, team, run };
  const isMission = run.mission !== null;
  const how = cleared === runs.length ? "good" : cleared === 0 ? "bad" : "fair";
  const [well, badly] = isMission ? ["Won", "Not won"] : run.is_farm ? ["Done", "Failed"] : ["Cleared", "Not cleared"];
  const did = cleared > 0 ? well : badly;
  const killed = runs.reduce((sum, it) => sum + it.killed, 0) / runs.length;
  const inAll = ` in all ${runs.length} runs`;
  const inSome = ` in ${cleared || "any"} of ${runs.length} runs`;
  const often = runs.length === 1 ? "" : cleared === runs.length || (cleared === 0 && run.is_farm) ? inAll : inSome;
  const withShrines = runs.some((it) => it.shrines.length > 0);

  if (details) {
    return (
      <main className="results in-detail">
        <Details game={game} session={session} {...details} close={() => setDetails(null)} />
      </main>
    );
  }
  return (
    <main className="results" ref={page}>
      <section className="pane result" aria-label="Result">
        <div className="body">
          {before}
          <h2>
            <span className={how}>{did}</span>
            {often}
          </h2>
          <p className="quiet">
            {team.name} on {map}
            {run.is_farm && `. It killed ${tenths(killed)} of ${count(run.killed + run.left, "foe")}${runs.length > 1 ? " on average" : ""}.`}
            {!isOpen && (
              <button type="button" className="plain" onClick={() => open(team)}>
                Open this team
              </button>
            )}
          </p>
          <table className="runs">
            <caption className="unseen">All runs</caption>
            <thead>
              <tr>
                <th>Run</th>
                <th>End</th>
                <th className="number">Time</th>
                <th className="number">In fights</th>
                <th className="number">Killed</th>
                <th className="number">Deaths</th>
                {withShrines && (
                  <th className="number" title="How often the party was back at a shrine">
                    Shrine
                  </th>
                )}
              </tr>
            </thead>
            <tbody>
              {runs.map((it) => (
                <tr key={it.seed} className={it === run ? "shown" : ""} onClick={() => chooseRun(it)}>
                  <td>
                    <button type="button" className="bare" aria-pressed={it === run} aria-label={capitalRun(it, session.first)}>
                      {it.seed - session.first + 1}
                    </button>
                  </td>
                  <td className={isSuccess(it) ? "good" : "bad"} title={it.error ?? undefined}>
                    {endOf(it)}
                  </td>
                  <td className="number">{timeOf(lengthOf(it) * 1_000)}</td>
                  <td className="number">{timeOf(secondsInFights(it) * 1_000)}</td>
                  <td className="number" title={it.left > 0 ? `${count(it.left, "foe")} still alive` : "No foe is left"}>
                    {it.left > 0 ? `${it.killed} of ${it.killed + it.left}` : it.killed}
                  </td>
                  <td className="number">{deathsIn(it)}</td>
                  {withShrines && <td className="number">{it.shrines.length}</td>}
                </tr>
              ))}
            </tbody>
          </table>
          <section className="findings">
            <h3>What stands out{runs.length > 1 && ` in ${capitalRun(run, session.first).toLowerCase()}`}</h3>
            <ul>
              {found.map((it) => (
                <li key={it.text} className={it.is}>
                  <Icon of={it.is === "good" ? "check" : it.is === "fair" ? "flag" : "close"} />
                  <span>
                    <span className="unseen">{{ bad: "Bad: ", fair: "Could be better: ", good: "Good: " }[it.is]}</span>
                    {it.text}
                  </span>
                </li>
              ))}
            </ul>
          </section>
          {run.mission && <Course mission={run.mission} />}
          {after}
          <NotSimulated session={session} />
        </div>
        <div className="links" role="group" aria-label="Everything in detail">
          {LINKS.map(([tab, name]) => (
            <button key={tab} type="button" className="ghost" title={`${TABS[tab]} in detail`} onClick={() => detail({ tab })}>
              {name}
            </button>
          ))}
          {mayMake(me().user) && <FilmButton key={session.number} {...shown} />}
        </div>
      </section>
      {ground && <Ground key={run.seed} game={game} team={team} ground={ground} run={run} fight={fight} clock={clock} />}
      <Fights run={run} chosen={chosen} choose={chooseFight} />
      <Replay
        {...shown}
        clock={clock}
        chosen={chosen}
        choose={chooseFight}
        detail={(tab, who, fight) => detail({ tab, who, seed: run.seed, fight })}
      />
      <Foes {...shown} />
    </main>
  );
}

/** Plays the run once more for the fight cinema, and goes there. While that takes its time, another run can be shown. */
function FilmButton({ game, team, run }: Shown) {
  const [state, setState] = useState<{ isBusy: boolean; failed: string }>({ isBusy: false, failed: "" });
  const stop = useRef(new AbortController());
  useEffect(() => () => stop.current.abort(), []);
  const make = () => {
    stop.current = new AbortController();
    const { signal } = stop.current;
    setState({ isBusy: true, failed: "" });
    makeFilm(game, team, run.seed, signal).then(
      (address) => void (signal.aborted || location.assign(address)),
      (error: unknown) => void (signal.aborted || setState({ isBusy: false, failed: whyOf(error) })),
    );
  };
  return (
    <>
      <button type="button" className="ghost film" disabled={state.isBusy} onClick={make} title="Plays this run once more, and shows it in the fight cinema. Only admins can see it">
        <Icon of="play" />
        {state.isBusy ? "Making the film" : "Watch in 3D"}
      </button>
      {state.failed && (
        <span className="wrong" role="alert">
          {state.failed}
        </span>
      )}
    </>
  );
}

/** The goals of a mission, and what happened in it when. */
function Course({ mission }: { mission: Mission }) {
  const { goals, steps } = mission;
  return (
    <section className="course">
      <h3>How the mission went</h3>
      <div>
        <table>
          <thead>
            <tr>
              <th>Goal</th>
              <th className="number">Reached</th>
            </tr>
          </thead>
          <tbody>
            {goals.map((it) => (
              <tr key={it.name}>
                <td>{it.name}</td>
                <td className="number">{it.reached === null ? "Not reached" : timeOf(it.reached * 1_000)}</td>
              </tr>
            ))}
          </tbody>
        </table>
        <table>
          <thead>
            <tr>
              <th>What happened</th>
              <th className="number">Time</th>
            </tr>
          </thead>
          <tbody>
            {steps.map((it) => (
              <tr key={it.name}>
                <td>{capital(it.name)}</td>
                <td className="number">{timeOf(it.at * 1_000)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

const perSecond = (value: number, seconds: number) => (seconds > 0 ? value / seconds : 0);

/** What each member did when: fights over the time of the run, with the numbers of all of them below, or one fight with each skill. */
function Replay(
  props: Shown & {
    clock: Clock;
    chosen: number | null;
    choose: (fight: number | null) => void;
    detail: (tab: Tab, who: number | null, fight: number | null) => void;
  },
) {
  const { run, clock, chosen, choose, detail } = props;
  const fight = chosen === null ? undefined : run.fights[chosen];
  return (
    <section className="pane replay" aria-label="Members">
      <div className="head">
        <PlayButton clock={clock} />
        <small>
          <Time clock={clock} /> of {timeOf(clock.end)}
          {!fight && <span className="does">, damage of each member over time</span>}
        </small>
        <div className="tabs last" role="group" aria-label="What to look at">
          <button type="button" className="ghost" aria-pressed={!fight} onClick={() => choose(null)}>
            All fights
          </button>
          {fight && (
            <button type="button" className="ghost" aria-pressed>
              Fight at {timeOf(fight.from)}
            </button>
          )}
        </div>
      </div>
      {fight ? (
        <OneFight {...props} fight={fight} detail={() => detail("rotation", null, chosen)} />
      ) : (
        <div className="body">
          <Strips {...props} />
          <Members {...props} detail={(tab, who) => detail(tab, who, null)} />
        </div>
      )}
    </section>
  );
}

function PlayButton({ clock }: { clock: Clock }) {
  const plays = usePlays(clock);
  return (
    <button type="button" className="act" onClick={() => clock.toggle()}>
      <Icon of={plays ? "pause" : "play"} />
      {plays ? "Pause" : "Play"}
    </button>
  );
}

const Time = ({ clock }: { clock: Clock }) => <output>{timeOf(useNow(clock))}</output>;

function Strips({ game, team, run, clock, choose }: Shown & { clock: Clock; choose: (fight: number) => void }) {
  const place = (from: number, to: number) => ({ left: `${(100 * from) / clock.end}%`, width: `${(100 * (to - from)) / clock.end}%` });
  const { damage, most } = useMemo(() => {
    const damage = damageInFights(run);
    const each = damage.flatMap((all) => all.map((it, at) => perSecond(it, lengthInSeconds(run.fights[at]!))));
    return { damage, most: Math.max(1, ...each) };
  }, [run]);
  return (
    <div className="strips">
      <div className="strip of-time">
        <span className="name">Time</span>
        <span className="health">Health</span>
        <Slider run={run} clock={clock} />
      </div>
      {team.members.map((member, at) => (
        <div key={at} className={`strip of-${member.profession}`}>
          <span className="name">{member.name}</span>
          <Health run={run} clock={clock} member={at} />
          <div className="track">
            {run.fights.map((fight, index) => {
              const all = damage[at]?.[index] ?? 0;
              const each = perSecond(all, lengthInSeconds(fight));
              const died = fight.deaths.filter((it) => it.member === at);
              return (
                <i
                  key={index}
                  className="fight"
                  style={{ ...place(fight.from, fight.to), "--part": `${Math.round(18 + (82 * each) / most)}%` }}
                  onClick={() => choose(index)}
                  {...hint(() => (
                    <div className="card">
                      <h4>{member.name}</h4>
                      <p>
                        {number(all)} damage in the fight at {timeOf(fight.from)}, {tenths(each)} a second
                      </p>
                      {died.map((it) => (
                        <p key={it.t}>
                          Died at {timeOf(it.t)}
                          {it.by && `, killed by ${it.by} with ${it.skill === 0 ? "an attack" : game.skillName(it.skill)}`}
                        </p>
                      ))}
                    </div>
                  ))}
                />
              );
            })}
            {run.fights.flatMap((fight) =>
              fight.deaths.filter((it) => it.member === at).map((it) => <i key={it.t} className="died-here" style={{ left: place(it.t, it.t).left }} />),
            )}
          </div>
        </div>
      ))}
      <Cursor clock={clock} />
    </div>
  );
}

const lengthInSeconds = (fight: Fight) => Math.max(1, (fight.to - fight.from) / 1_000);

function Slider({ run, clock }: { run: Run; clock: Clock }) {
  const now = useNow(clock);
  return (
    <input
      type="range"
      aria-label="Time"
      aria-valuetext={timeOf(now)}
      min={0}
      max={clock.end}
      step={run.looks.every}
      value={now}
      onInput={(event) => clock.set(Number(event.currentTarget.value))}
    />
  );
}

function Cursor({ clock }: { clock: Clock }) {
  return (
    <div className="cursor" aria-hidden="true">
      <i style={{ left: `${(100 * useNow(clock)) / clock.end}%` }} />
    </div>
  );
}

function Health({ run, clock, member }: { run: Run; clock: Clock; member: number }) {
  const { looks } = run;
  const percent = looks.health[Math.min(looks.at.length - 1, Math.floor(useNow(clock) / looks.every))]?.[member] ?? 0;
  if (percent <= 0) return <span className="health bad">dead</span>;
  return (
    <span className="health" title={`${Math.round(percent)}% health`}>
      <span className="meter">
        <span style={{ width: `${percent}%` }} />
      </span>
    </span>
  );
}

function Members({ game, team, run, detail }: Shown & { detail: (tab: Tab, who: number) => void }) {
  const [open, setOpen] = useState<number | null>(null);
  const seconds = secondsInFights(run);
  const all = run.members;
  const rows: { name: string; title?: string; values: number[]; show: (value: number, at: number) => string }[] = [
    { name: "Damage", title: "Also that of its spirits, minions and hexes", values: all.map(damageBy), show: number },
    { name: "A second in fights", values: all.map((it) => perSecond(damageBy(it), seconds)), show: tenths },
    { name: "Healing", values: all.map(healingBy), show: number },
    { name: "Damage taken", values: all.map((it) => it.taken), show: number },
    { name: "Deaths", values: all.map((it) => it.deaths), show: String },
    { name: "Mean energy", values: all.map((it) => it.mean_energy), show: (it, at) => `${Math.round(it)} of ${Math.round(all[at]!.most_energy)}` },
    { name: "Without energy", title: "Part of the time in fights", values: all.map((it) => it.without_energy), show: (it) => `${Math.round(it)}%` },
  ];
  /** Those whose highest number says something. */
  const compared = 4;
  const own = open === null ? undefined : all[open];
  return (
    <>
      <div className="wide">
        <table className="members">
          <thead>
            <tr>
              <th>Member</th>
              {all.map((_, at) => (
                <th key={at} className="number">
                  <button type="button" className="bare" aria-expanded={open === at} title="See each skill" onClick={() => setOpen(open === at ? null : at)}>
                    {team.members[at]?.name}
                  </button>
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map(({ name, title, values, show }, row) => {
              const most = Math.max(...values);
              return (
                <tr key={name}>
                  <th scope="row" title={title}>
                    {name}
                  </th>
                  {values.map((it, at) => (
                    <td key={at} className={`number ${open === at ? "shown" : ""} ${row < compared && it > 0 && it === most ? "most" : ""}`}>
                      {show(it, at)}
                    </td>
                  ))}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {open !== null && own ? (
        <section className="one-member">
          <div className="line">
            <h3>{team.members[open]?.name}</h3>
            <button type="button" className="plain" onClick={() => detail("skills", open)}>
              Recharge and use of each skill
            </button>
            <button type="button" className="plain" onClick={() => detail("rotation", open)}>
              Rotation over time
            </button>
            <button type="button" className="plain" onClick={() => detail("effects", open)}>
              Buffs, hexes and conditions
            </button>
          </div>
          <Skills game={game} skills={own.skills} bar={team.members[open]?.skills ?? []} seconds={seconds} />
          <Effects game={game} effects={own.effects} />
          <Sets member={team.members[open]} sets={own.sets} />
        </section>
      ) : (
        <p className="quiet">Choose a name to see each skill, and a fight above to see who used what.</p>
      )}
    </>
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
    <table className="each">
      <thead>
        <tr>
          <th>Skill</th>
          <th className="number">Used</th>
          <th className="number">A minute in fights</th>
          <th className="number">Failed</th>
          <th className="number">Hits</th>
          <th>Damage</th>
          <th>Healing</th>
          <th className="number">Energy paid</th>
          <th className="number">Energy got</th>
        </tr>
      </thead>
      <tbody>
        {rows.map(({ id, own }) => (
          <tr key={id}>
            <td className="skill">
              {id !== 0 && <SkillPicture game={game} id={id} />}
              {id === 0 ? "Attacks" : game.skillName(id)}
            </td>
            <td className="number">{id === 0 ? "" : own.used}</td>
            <td className="number">{id === 0 ? "" : tenths(perSecond(own.used * 60, seconds))}</td>
            <td className="number">{own.failed || ""}</td>
            <td className="number">{own.hits || ""}</td>
            <td>{damageOf(own) > 0 && <Amount value={damageOf(own)} most={damage} text={number(damageOf(own))} />}</td>
            <td>{own.healing > 0 && <Amount value={own.healing} most={healing} text={number(own.healing)} />}</td>
            <td className="number">{own.energy_paid ? number(own.energy_paid) : ""}</td>
            <td className="number">{own.energy_got ? number(own.energy_got) : ""}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function Sets({ member, sets }: { member: Member | undefined; sets: Record<string, OfSet> }) {
  if (!member || member.otherSets.length === 0) return null;
  return (
    <div className="effects of-sets">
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
    <div className="effects">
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

type SortOfFights = "From" | "Seconds" | "Killed" | "Dealt" | "Taken" | "Healed";
const killedIn = (fight: Fight) => Object.values(fight.killed).reduce((sum, it) => sum + it, 0);
const NUMBERS: Record<SortOfFights, (fight: Fight) => number> = {
  From: (it) => -it.from,
  Seconds: (it) => it.to - it.from,
  Killed: killedIn,
  Dealt: (it) => it.dealt,
  Taken: (it) => it.taken,
  Healed: (it) => it.healed,
};
/** Taken by the party in a second. */
const MUCH_DAMAGE = 10;

function Fights({ run, chosen, choose }: { run: Run; chosen: number | null; choose: (fight: number | null) => void }) {
  const [onlyDeaths, setOnlyDeaths] = useState(false);
  const [sort, setSort] = useState<SortOfFights>("From");
  const rows = run.fights
    .map((fight, at) => ({ fight, at }))
    .filter(({ fight }) => !onlyDeaths || fight.deaths.length > 0)
    .sort((a, b) => NUMBERS[sort](b.fight) - NUMBERS[sort](a.fight));
  const shown = useRef<HTMLTableRowElement>(null);
  // It can also be chosen with the keyboard
  useEffect(() => {
    if (chosen !== null && matchMedia("(min-width: 901px)").matches) shown.current?.scrollIntoView({ block: "nearest" });
  }, [chosen]);
  return (
    <section className="pane fights" aria-label="Fights">
      <div className="head">
        <h2>{count(run.fights.length, "fight")}</h2>
        {run.fights.some((it) => it.deaths.length > 0) && (
          <label className="check last">
            <input type="checkbox" checked={onlyDeaths} onChange={(event) => setOnlyDeaths(event.currentTarget.checked)} />
            Only with deaths
          </label>
        )}
      </div>
      <div className="body">
        <table>
          <thead>
            <tr>
              {(Object.keys(NUMBERS) as SortOfFights[]).map((it) => (
                <th key={it} className="number">
                  <button type="button" className="bare" aria-pressed={it === sort} title={`Sort by ${it.toLowerCase()}`} onClick={() => setSort(it)}>
                    {it}
                  </button>
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map(({ fight, at }) => (
              <tr
                key={at}
                ref={at === chosen ? shown : undefined}
                className={at === chosen ? "shown" : ""}
                title={`${capital(listOf(fight.killed))} killed`}
                onClick={() => choose(at === chosen ? null : at)}
              >
                <td className="number">
                  <button type="button" className="bare" aria-pressed={at === chosen}>
                    {timeOf(fight.from)}
                  </button>
                </td>
                <td className="number">{Math.round((fight.to - fight.from) / 1_000)}</td>
                <td className="number">{killedIn(fight)}</td>
                <td className="number">{number(fight.dealt)}</td>
                <td className={`number ${fight.deaths.length > 0 || fight.taken / lengthInSeconds(fight) > MUCH_DAMAGE ? "bad" : ""}`}>
                  {fight.deaths.length > 0 && <span title={count(fight.deaths.length, "death")}>{"✕".repeat(Math.min(3, fight.deaths.length))} </span>}
                  {number(fight.taken)}
                </td>
                <td className="number">{number(fight.healed)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

function OneFight(props: Shown & { fight: Fight; clock: Clock; detail: () => void }) {
  const { fight, detail } = props;
  return (
    <div className="body">
      <div className="line">
        <p>
          {capital(listOf(fight.killed, 5))} killed in {Math.round(lengthInSeconds(fight))} seconds.
        </p>
        <button type="button" className="plain" onClick={detail}>
          This fight in detail
        </button>
      </div>
      <Timeline {...props} />
      {fight.deaths.map((death, index) => (
        <Died key={index} {...props} death={death} />
      ))}
    </div>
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
    <svg className="timeline" viewBox={`0 0 ${NAMES + LINE + 10} ${height + 22}`} role="img" aria-label="Skills used in this fight">
      {ticks.map((seconds) => {
        const at = x(fight.from + seconds * 1_000);
        return (
          <g key={seconds} className="tick">
            <path d={`M${at} 0V${height}`} />
            <text x={at} y={height + 16}>
              {seconds} s
            </text>
          </g>
        );
      })}
      {team.members.map((member, at) => (
        <text key={at} className="who" x={0} y={LANE * at + LANE / 2 + 4}>
          {member.name}
        </text>
      ))}
      {fight.used.map(([time, member, skill], index) => (
        <g
          key={index}
          className={`use of-${game.skills.get(skill)?.profession ?? "nobody"}`}
          {...hint(() => (
            <div className="card">
              <h4>{game.skillName(skill)}</h4>
              <p className="quiet">
                {team.members[member]?.name} after {tenths((time - fight.from) / 1_000)} s
              </p>
            </div>
          ))}
        >
          <rect className="reach" x={x(time) - 6} y={LANE * member} width={12} height={LANE} />
          <rect className="mark" x={x(time) - 2.5} y={LANE * member + 6} width={5} height={LANE - 12} rx={2} />
        </g>
      ))}
      {fight.deaths.map((death, index) => (
        <path
          key={index}
          className="death"
          d={`M${x(death.t) - 6} ${LANE * death.member + 9}l12 12m0-12l-12 12`}
          {...hint(() => (
            <p className="card">{team.members[death.member]?.name} died</p>
          ))}
        />
      ))}
    </svg>
  );
}

function Died({ game, team, death }: Shown & { death: Death }) {
  const how = (skill: number) => (skill === 0 ? "an attack" : game.skillName(skill));
  return (
    <div className="died">
      <h4>
        {team.members[death.member]?.name} died at {timeOf(death.t)}
        {death.by && `, killed by ${death.by} with ${how(death.skill)}`}
      </h4>
      <ul>
        {death.hits.map((hit, at) => (
          <li key={at}>
            <span className="number">{tenths(hit.before / 1_000)} s before</span>
            <span className="number">−{number(hit.points)}</span>
            <span>
              {hit.by} with {how(hit.skill)}
            </span>
          </li>
        ))}
      </ul>
      {death.hits.length === 0 && <p className="quiet">No hit came before it. Degeneration of health did it.</p>}
    </div>
  );
}

function Foes({ game, run }: Shown) {
  const [open, setOpen] = useState<string | null>(null);
  const kinds = run.kinds.map((kind, at) => {
    const all = run.foes.filter((it) => it.kind === at && (!it.aside || it.died !== null));
    return { ...kind, at, all: all.length, dead: all.filter((it) => it.died !== null).length, byFoes: all.filter(isKilledByFoes).length };
  }).filter((it) => it.all > 0 || it.to_party > 0);
  const isWar = kinds.some((it) => it.byFoes > 0);
  return (
    <section className="pane foes" aria-label="Foes">
      <div className="head">
        <h2>Foes</h2>
        <small>{run.killed} killed</small>
      </div>
      <div className="body">
      <table>
        <thead>
          <tr>
            <th>Name</th>
            <th className="number">Level</th>
            <th className="number">Killed</th>
            {isWar && <th className="number">By foes</th>}
            <th className="number" title="To the party">
              Damage
            </th>
            <th className="number" title="Members of the party that it killed">
              Kills
            </th>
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
                <tr className={open === key ? "shown" : ""}>
                  <td>
                    <button
                      type="button"
                      className="bare"
                      aria-expanded={open === key}
                      disabled={skills.length === 0}
                      onClick={() => setOpen(open === key ? null : key)}
                    >
                      {kind.name}
                    </button>
                  </td>
                  <td className="number">{kind.level}</td>
                  <td className="number">
                    {kind.dead} of {kind.all}
                  </td>
                  {isWar && <td className="number">{kind.byFoes || ""}</td>}
                  <td className="number">{number(kind.to_party)}</td>
                  <td className={`number ${kind.kills > 0 ? "bad" : ""}`}>{kind.kills}</td>
                </tr>
                {open === key && (
                  <tr className="more">
                    <td colSpan={isWar ? 6 : 5}>
                      <table className="each">
                        <thead>
                          <tr>
                            <th>Skill</th>
                            <th className="number">Used</th>
                            <th className="number">Hits</th>
                            <th title="Also to spirits and minions">Damage</th>
                            <th className="number">Healing</th>
                          </tr>
                        </thead>
                        <tbody>
                          {skills.map(([id, own]) => (
                            <tr key={id}>
                              <td className="skill">{id === "0" ? "Attacks" : game.skillName(Number(id))}</td>
                              <td className="number">{own.used || ""}</td>
                              <td className="number">{own.hits || ""}</td>
                              <td>
                                <Amount value={damageOf(own)} most={damage} text={number(damageOf(own))} />
                              </td>
                              <td className="number">{own.healing ? number(own.healing) : ""}</td>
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
      </div>
    </section>
  );
}

function NotSimulated({ session }: { session: Session }) {
  const all = Object.entries(session.missing ?? {}).filter(([, names]) => names.length > 0);
  if (all.length === 0) return null;
  return (
    <details className="missing">
      <summary>What the simulation does not know yet</summary>
      <ul>
        {all.map(([what, names]) => (
          <li key={what}>
            {capital(what.replaceAll("_", " "))}: {names.join(", ")}
          </li>
        ))}
      </ul>
    </details>
  );
}
