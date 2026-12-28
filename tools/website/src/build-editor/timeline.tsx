// One fight over time: a line for each member with its skills in their order, or a line for each skill of one member with its recharge.

import type { ReactNode } from "react";
import { CALM, spanOf, type End, type On, type Part, type Span, type Use } from "./events";
import type { Game } from "./numbers";
import { clock, tenths, type Fight } from "./runs";
import { isOfFoes } from "./sums";
import { nameOf, nameOfEffect, percent, type About } from "./tables";
import type { Team } from "./team";
import { hint, SkillPicture } from "./ui";

export const WORDS_OF_END: Record<End, string> = {
  done: "",
  failed: "Did nothing",
  interrupted: "Interrupted",
  knocked_down: "Stopped by a knock down",
  died: "Stopped by death",
  given_up: "Given up for something else",
};

export function wordsOfTarget(team: Team, { isOnItself, helper, target }: Use): string {
  if (isOnItself) return "itself";
  const name = nameOf(team, target);
  return helper ? `${helper.toLowerCase()} of ${name}` : name;
}

/** What is shown of a fight: also what was used right before it. */
export function windowOf({ run }: Part, fight: Fight): Span {
  const before = run.fights[run.fights.indexOf(fight) - 1];
  return [Math.max(before?.to ?? 0, fight.from - CALM, 0), fight.to + 1_000];
}

/** Pixels for a second. */
export const SIZES = { Small: 12, Medium: 26, Large: 60 } as const;
export type Size = keyof typeof SIZES;

interface Lane {
  key: string;
  name: ReactNode;
  marks: ReactNode;
  /** Lines of pictures above each other. */
  high?: number;
  kind?: string;
}
interface Group {
  name: string;
  lanes: Lane[];
}

const PICTURE = 26;
const STEPS = [1, 2, 5, 10, 15, 30, 60];
/** Between two times on the axis. */
const APART = 70;

type Place = (span: Span) => { left: string; width: string };

export function Timeline(props: About & { part: Part; fight: Fight; size: Size; withFoes: boolean }) {
  const { team, part, fight, who, size, withFoes } = props;
  const { run, told } = part;
  const [from, to] = windowOf(part, fight);
  const scale = SIZES[size];
  const place: Place = ([begin, end]) => {
    const left = Math.max(from, begin);
    return { left: `${((left - from) / (to - from)) * 100}%`, width: `${(Math.max(0, Math.min(to, end) - left) / (to - from)) * 100}%` };
  };
  const isIn = (it: { from: number; to: number }) => it.from <= to && it.to >= from;
  const uses = told.uses.filter(isIn);
  const shown: Shown = { ...props, uses, place, isIn, from, to, scale };
  const groups = who === null ? ofParty(shown, withFoes) : ofMember(shown, who);
  const step = STEPS.find((it) => it * scale >= APART) ?? 120;
  const ticks: number[] = [];
  for (let at = Math.ceil(from / 1_000 / step) * step; at * 1_000 <= to; at += step) ticks.push(at * 1_000);
  const dead = who === null ? [] : deadIn(part, who);
  return (
    <div className="rotation" tabIndex={0} role="group" aria-label={`Skills in the fight at ${clock(fight.from)}. The list below has the same as text.`}>
      <div className="lanes" style={{ minWidth: `calc(var(--names) + ${Math.round(((to - from) / 1_000) * scale)}px)` }}>
        <div className="lane times">
          <div className="name" />
          <div className="track">
            {ticks.map((it) => (
              <span key={it} className="tick" style={{ left: place([it, it]).left }}>
                {clock(it)}
              </span>
            ))}
          </div>
        </div>
        {groups.map((group) => (
          <div key={group.name} className="group">
            <h4>
              <span>{group.name}</span>
            </h4>
            {group.lanes.map((it) => (
              <div key={it.key} className={`lane ${it.kind ?? ""}`} style={{ "--high": it.high ?? 1 }}>
                <div className="name">{it.name}</div>
                <div className="track">
                  {ticks.map((at) => (
                    <i key={at} className="tick" style={{ left: place([at, at]).left }} />
                  ))}
                  <i className="begins" style={{ left: place([fight.from, fight.from]).left }} />
                  {dead.filter(([begin, end]) => isIn({ from: begin, to: end })).map((span) => (
                    <i key={span[0]} className="dead" style={place(span)} />
                  ))}
                  {it.marks}
                </div>
              </div>
            ))}
          </div>
        ))}
      </div>
    </div>
  );
  function deadIn({ run }: Part, member: number): Span[] {
    const back = run.details.revived.filter(([, it]) => it === member + 1).map(([t]) => t);
    return run.details.died.filter(([, it]) => it === member + 1).map(([t]) => [t, back.find((it) => it >= t) ?? to]);
  }
  function ofParty(shown: Shown, withFoes: boolean): Group[] {
    const members = team.members.map((it, member): Lane => {
      const own = uses.filter((use) => use.by.member === member);
      const { marks, high } = pictures(shown, own);
      const deaths = deadIn(part, member).filter(([begin, end]) => isIn({ from: begin, to: end }));
      const all = [
        ...deaths.map((span) => (
          <i key={`dead ${span[0]}`} className="dead" style={place(span)} {...hint(() => <Card name={`${it.name} was dead`} lines={[timesOf(shown, span)]} />)} />
        )),
        ...marks,
      ];
      return { key: `${member}`, name: it.name, marks: all, high };
    });
    const groups: Group[] = [{ name: "The party", lanes: members }];
    const foes = new Set(run.seen.filter((it) => it.side === "foe").map((it) => it.id));
    const killed = run.details.died.filter(([t, it]) => foes.has(it) && t >= from && t <= to);
    const marks = killed.map(([t, it]) => {
      const { name } = told.whoIs(it);
      return <i key={`${t} ${it}`} className="killed" style={{ left: place([t, t]).left }} {...hint(() => <Card name={`${name} died`} lines={[`At ${clock(t)}`]} />)} />;
    });
    const lanes: Lane[] = [{ key: "killed", name: "Killed", marks, kind: "low" }];
    if (withFoes) {
      const kinds = new Map(uses.filter((it) => it.by.is === "foe").map((it) => [it.by.key, it.by.name]));
      for (const [key, name] of kinds) {
        lanes.push({ key, name, ...pictures(shown, uses.filter((it) => it.by.key === key)) });
      }
    }
    return [...groups, { name: "Foes", lanes }];
  }
}

interface Shown extends About {
  part: Part;
  fight: Fight;
  uses: Use[];
  place: Place;
  isIn: (it: { from: number; to: number }) => boolean;
  from: number;
  to: number;
  scale: number;
}

function Card({ name, lines }: { name: string; lines: (string | false | null)[] }) {
  return (
    <div className="card">
      <h4>{name}</h4>
      {lines.filter((it) => it).map((it) => (
        <p key={`${it}`}>{it}</p>
      ))}
    </div>
  );
}

const timesOf = ({ to }: Shown, [begin, end]: Span) =>
  `${clock(begin)}, for ${tenths((end - begin) / 1_000)} s${end > to ? ", also after this fight" : ""}`;

function cardOf({ game, team, part }: Shown, use: Use) {
  const { recharging } = part.run.details;
  const again = recharging.find(([begin, , member, skill]) => member === use.by.member && skill === use.skill && begin >= use.from && begin <= use.to + 500);
  const lines = [
    `${nameOf(team, use.by)} at ${clock(use.from)}, on ${wordsOfTarget(team, use)}`,
    use.to > use.from && `${tenths((use.to - use.from) / 1_000)} s to use it`,
    use.energy > 0 && `${use.energy} energy`,
    again ? `${tenths((again[1] - again[0]) / 1_000)} s to recharge` : null,
    WORDS_OF_END[use.end],
  ];
  return <Card name={game.skillName(use.skill)} lines={lines} />;
}

/** Skills by their pictures, below each other where they would lie on each other. */
function pictures(shown: Shown, uses: Use[]): { marks: ReactNode[]; high: number } {
  const { game, place, scale } = shown;
  const free: number[] = [];
  const marks = uses.map((use, at) => {
    const row = free.findIndex((it) => it <= use.from);
    const line = row < 0 ? free.length : row;
    free[line] = use.from + Math.max((PICTURE / scale) * 1_000, use.to - use.from);
    const { left } = place(spanOf(use));
    return (
      <span key={at} className={`used ${use.end === "done" ? "" : "lost"}`} style={{ left, "--line": line }} {...hint(() => cardOf(shown, use))}>
        <SkillPicture game={game} id={use.skill} />
      </span>
    );
  });
  return { marks, high: Math.max(1, free.length) };
}

function ofMember(shown: Shown, member: number): Group[] {
  const { game, team, part, place, isIn, from, to } = shown;
  const { run, told } = part;
  const { details, looks } = run;
  const { skills } = team.members[member]!;
  const uses = shown.uses.filter((it) => it.by.member === member);
  const spans = (rows: [from: number, to: number, member: number, skill: number][], skill: number) =>
    rows.filter(([begin, end, own, it]) => own === member && it === skill && isIn({ from: begin, to: end })).map(([begin, end]): Span => [begin, end]);
  const bar = [...new Set([...skills.filter((it) => it !== 0), ...uses.map((it) => it.skill)])];
  const ofBar = bar.map((skill): Lane => {
    const own = uses.filter((it) => it.skill === skill);
    const again = spans(details.recharging, skill).map((it) => (
      <i key={`again ${it[0]}`} className="again" style={place(it)} {...hint(() => <Card name={`${game.skillName(skill)} recharges`} lines={[timesOf(shown, it)]} />)} />
    ));
    const unpaid = spans(details.unpaid, skill).map((it) => (
      <i
        key={`unpaid ${it[0]}`}
        className="unpaid"
        style={place(it)}
        {...hint(() => <Card name={`Not enough ${game.skills.get(skill)?.adrenaline ? "adrenaline" : "energy"} for ${game.skillName(skill)}`} lines={[timesOf(shown, it)]} />)}
      />
    ));
    const marks = own.map((it, at) => (
      <i key={`use ${at}`} className={`use ${it.end === "done" ? "" : "lost"}`} style={place(spanOf(it))} {...hint(() => cardOf(shown, it))} />
    ));
    return { key: `${skill}`, name: <Named game={game} id={skill} name={game.skillName(skill)} />, marks: [again, unpaid, marks] };
  });
  const attacks = details.attacks.filter(([t, by]) => by === member + 1 && t >= from && t <= to);
  if (attacks.length > 0) {
    const marks = attacks.map(([t], at) => <i key={at} className="attack" style={{ left: place([t, t]).left }} />);
    ofBar.push({ key: "attacks", name: "Attacks with the weapon", marks, kind: "low" });
  }

  const states: Lane[] = [];
  const course = (key: string, name: string, values: number[][], most: number, show: (value: number) => string) => {
    const first = Math.max(0, Math.floor(from / looks.every));
    const all = values.slice(first, Math.ceil(to / looks.every) + 1).map((it, at) => ({ t: (first + at) * looks.every, value: it[member] ?? 0 }));
    const x = (t: number) => (1_000 * (t - from)) / (to - from);
    const points = all.map((it) => `${x(it.t).toFixed(1)},${(100 - (100 * Math.min(it.value, most)) / most).toFixed(1)}`).join(" ");
    const marks = [
      <svg key="line" viewBox="0 0 1000 100" preserveAspectRatio="none" aria-hidden="true">
        <polyline points={points} />
      </svg>,
      ...all.map(({ t, value }) => (
        <i key={t} className="look" style={place([t, t + looks.every])} {...hint(() => <Card name={`${name.split(",")[0]} ${show(value)}`} lines={[clock(t)]} />)} />
      )),
    ];
    states.push({ key, name, marks, kind: `course ${key}` });
  };
  course("health", "Health", looks.health, 100, percent);
  const energy = Math.max(1, run.members[member]?.most_energy ?? 1);
  course("energy", `Energy, at most ${Math.round(energy)}`, looks.energy, energy, (value) => `${Math.round(value)}`);
  const falls = details.knocked_down.filter(([t, , target, lasts]) => target === member + 1 && isIn({ from: t, to: t + lasts }));
  if (falls.length > 0) {
    const marks = falls.map(([t, by, , lasts]) => {
      const card = () => <Card name={`Knocked down by ${nameOf(team, told.whoIs(by))}`} lines={[timesOf(shown, [t, t + lasts])]} />;
      return <i key={t} className="bad" style={place([t, t + lasts])} {...hint(card)} />;
    });
    states.push({ key: "falls", name: "Knocked down", marks, kind: "low" });
  }
  if (member === 0 && details.sets.length > 0) {
    // The game begins with the first one in the hands
    const taken: [t: number, set: number][] = [[0, 1], ...details.sets];
    const all = taken.map(([t, set], at) => ({ from: t, to: taken[at + 1]?.[0] ?? run.seconds * 1_000, set }));
    const marks = all.filter(isIn).map((it) => (
      <i key={it.from} className={`set ${it.set % 2 === 0 ? "" : "other"}`} style={place(spanOf(it))}>
        {it.set}
      </i>
    ));
    states.push({ key: "sets", name: "Weapon set", marks, kind: "low" });
  }

  const had = told.on.filter((it) => it.on.member === member && isIn(it));
  const good = effectLanes(shown, had.filter((it) => !isOfFoes(it.by)), "good");
  const bad = effectLanes(shown, had.filter((it) => isOfFoes(it.by)), "bad");
  const brought = effectLanes(shown, told.on.filter((it) => it.on.is === "foe" && it.by.member === member && isIn(it)), "many");
  return [
    { name: "Skills", lanes: ofBar },
    { name: "Health and energy", lanes: states },
    { name: "From the party", lanes: good },
    { name: "From foes and the ground", lanes: bad },
    { name: "Put on foes", lanes: brought },
  ].filter((it) => it.lanes.length > 0);
}

const Named = ({ game, id, name }: { game: Game; id: number; name: string }) => (
  <>
    <SkillPicture game={game} id={id} />
    <span title={name}>{name}</span>
  </>
);

function effectLanes(shown: Shown, all: On[], kind: "good" | "bad" | "many"): Lane[] {
  const { game, team, place } = shown;
  const rows = new Map<string, On[]>();
  for (const it of all) {
    const name = nameOfEffect(game, it);
    rows.set(name, [...(rows.get(name) ?? []), it]);
  }
  return [...rows].map(([name, own]) => {
    const { skill, condition } = own[0]!;
    const marks = own.map((it, at) => {
      const how = it.condition && it.skill !== 0 ? ` with ${game.skillName(it.skill)}` : "";
      const lines = [kind === "many" && `On ${it.on.name}`, `From ${nameOf(team, it.by)}${how}`, timesOf(shown, spanOf(it))];
      return <i key={at} className={kind} style={place(spanOf(it))} {...hint(() => <Card name={name} lines={lines} />)} />;
    });
    return { key: name, name: condition ? name : <Named game={game} id={skill} name={name} />, marks, kind: "effect" };
  });
}
