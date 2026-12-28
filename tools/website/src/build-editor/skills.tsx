// The skill bar of a member, and the list of all skills to fill it from.

import { memo, useDeferredValue, useMemo, useRef, useState, type DragEvent } from "react";
import type { Skill } from "./facts";
import { type Game, type Numbers } from "./numbers";
import { capital } from "../site/words";
import { putSkill } from "./rules";
import { useSeen } from "../site/ui";
import { SLOTS, type Member, type Team } from "./team";
import { Choose, CostList, Costs, hint, KindLine, SkillCard, SkillPicture, SkillWords, useNarrow, useWiki, type Prices } from "./ui";

const DRAGGED = "application/x-build-editor";
type Dragged = { skill: number; from: { member: number; slot: number } | null };

interface Props {
  game: Game;
  team: Team;
  member: Member;
  numbers: Numbers;
  change: (member: Member) => void;
}

function swapped(member: Member, a: number, b: number): Member {
  const skills = [...member.skills];
  [skills[a], skills[b]] = [skills[b]!, skills[a]!];
  return { ...member, skills };
}

/** The place after this one that is still empty, or the same one if the bar is full. */
function nextEmpty(member: Member, slot: number): number {
  const all = Array.from({ length: SLOTS }, (_, step) => (slot + step) % SLOTS);
  return all.find((it) => member.skills[it] === 0) ?? slot;
}

const without = (member: Member, slot: number): Member => ({ ...member, skills: member.skills.map((id, at) => (at === slot ? 0 : id)) });

/** The eight places. `slot` is the chosen one, or nothing if the member is not. `at` is the place of the member in the team. */
export function Slots(props: Props & { at: number; slot: number | null; choose: (slot: number) => void }) {
  const { game, team, member, at, numbers, change, slot, choose } = props;
  const [over, setOver] = useState<number | null>(null);

  const drop = (event: DragEvent, to: number) => {
    setOver(null);
    const data = event.dataTransfer?.getData(DRAGGED);
    if (!data) return;
    event.preventDefault();
    const { skill, from } = JSON.parse(data) as Dragged;
    const own = game.skills.get(skill);
    if (from?.member === at) change(swapped(member, from.slot, to));
    // From another bar it is a copy
    else if (own) change(putSkill(game, member, to, own));
    choose(to);
  };

  return (
    <div className="slots" role="group" aria-label={`Skills of ${member.name}`}>
      {member.skills.map((id, own) => {
        const skill = game.skills.get(id);
        const card = skill && hint(() => <SkillCard game={game} skill={skill} numbers={numbers} team={team} />);
        return (
          <button
            key={own}
            type="button"
            className={`slot ${over === own ? "over" : ""}`}
            aria-pressed={own === slot}
            aria-label={`Place ${own + 1}: ${id === 0 ? "empty" : game.skillName(id)}`}
            draggable={id !== 0}
            {...card}
            onClick={() => choose(own)}
            onContextMenu={(event) => {
              event.preventDefault();
              change(without(member, own));
            }}
            onKeyDown={(event) => {
              if (event.key === "Delete" || event.key === "Backspace") change(without(member, own));
              const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
              const to = own + step;
              if (step === 0 || to < 0 || to >= SLOTS) return;
              event.preventDefault();
              if (event.altKey) change(swapped(member, own, to));
              choose(to);
              const slots = event.currentTarget.parentElement!.children;
              (slots[to] as HTMLElement).focus();
            }}
            onDragStart={(event) =>
              event.dataTransfer?.setData(DRAGGED, JSON.stringify({ skill: id, from: { member: at, slot: own } } satisfies Dragged))
            }
            onDragOver={(event) => {
              if (!event.dataTransfer?.types.includes(DRAGGED)) return;
              event.preventDefault();
              setOver(own);
            }}
            onDragLeave={() => setOver(null)}
            onDrop={(event) => drop(event, own)}
          >
            <SkillPicture game={game} id={id} />
          </button>
        );
      })}
    </div>
  );
}

/** What is on the chosen place. */
function AboutPlace({ game, team, member, numbers, change, slot }: Props & { slot: number }) {
  const id = member.skills[slot]!;
  const skill = game.skills.get(id);
  return (
    <div className="about">
      <span className="number">{slot + 1}</span>
      <SkillPicture game={game} id={id} />
      {skill ? (
        <div>
          <div className="line">
            <h3>{skill.name}</h3>
            <Costs skill={skill} />
            <KindLine game={game} skill={skill} numbers={numbers} team={team} />
          </div>
          <SkillWords game={game} skill={skill} numbers={numbers} team={team} />
        </div>
      ) : (
        <p className="quiet">
          {id === 0
            ? `Place ${slot + 1} of ${member.name} is empty. Choose a skill from the list, or drag one there.`
            : `${game.skillName(id)} cannot be put on a bar outside of PvP.`}
        </p>
      )}
      {id !== 0 && (
        <button type="button" className="ghost" onClick={() => change(without(member, slot))}>
          Take off
        </button>
      )}
    </div>
  );
}

/** Which skills the list shows: those of the member, of one profession, or all. */
const OWN = "own";
const ALL = "all";
const PVE = "pve";

const byName = (a: Skill, b: Skill) => a.name.localeCompare(b.name);
const byNumber = (of: "energy" | "activation" | "recharge") => (a: Skill, b: Skill) => (a[of] ?? 0) - (b[of] ?? 0) || byName(a, b);

/** By the heads of the columns. */
const SORTS = {
  Name: byName,
  Attribute: (a: Skill, b: Skill) => (a.attribute ?? "~").localeCompare(b.attribute ?? "~") || byName(a, b),
  Energy: byNumber("energy"),
  Cast: byNumber("activation"),
  Recharge: byNumber("recharge"),
};
type Sort = keyof typeof SORTS;

/** What kind of skill it is, without what makes it special: "touch hex spell" is a "hex spell". */
const KINDS = [
  "attack",
  "binding ritual",
  "chant",
  "echo",
  "enchantment spell",
  "form",
  "glyph",
  "hex spell",
  "item spell",
  "nature ritual",
  "preparation",
  "shout",
  "signet",
  "stance",
  "trap",
  "ward spell",
  "weapon spell",
  "well spell",
];

interface ListProps extends Props {
  at: number;
  slot: number;
  /** Another member can be chosen here as well, where the team is not beside it. */
  choose: (slot: number, member?: number) => void;
}

export function SkillList(props: ListProps) {
  const { game, team, member, numbers, change, at, slot, choose } = props;
  const [from, setFrom] = useState(OWN);
  const [attribute, setAttribute] = useState<string | null>(null);
  const [kind, setKind] = useState<string | null>(null);
  const [elite, setElite] = useState(false);
  const [sort, setSort] = useState<Sort>("Name");
  const [search, setSearch] = useState("");
  const wanted = useDeferredValue(search).trim().toLowerCase();
  const isNarrow = useNarrow();

  const { profession, secondary } = member;
  const isHero = member.hero !== null;
  const offered = useMemo(
    () =>
      game.facts.skills.filter((skill) => {
        if (from === ALL) return true;
        if (from === PVE) return skill.pveOnly;
        if (from !== OWN) return skill.profession === from;
        if (isHero && skill.pveOnly) return false;
        return skill.profession === profession || skill.profession === secondary || !skill.profession;
      }),
    [game, from, profession, secondary, isHero],
  );
  const attributes = useMemo(() => {
    const names = [...new Set(offered.map((it) => it.attribute).filter((it) => it !== null))];
    return names.sort((a, b) => a.localeCompare(b));
  }, [offered]);
  const chosenAttribute = attribute && attributes.includes(attribute) ? attribute : null;
  const shown = useMemo(() => {
    const fits = (skill: Skill) =>
      (!chosenAttribute || skill.attribute === chosenAttribute) &&
      (!kind || skill.type.endsWith(kind)) &&
      (!elite || skill.elite) &&
      (!wanted ||
        skill.name.toLowerCase().includes(wanted) ||
        skill.type.includes(wanted) ||
        skill.effects.some((it) => it.text.toLowerCase().includes(wanted)));
    // What has it in its name comes first
    const inName = (skill: Skill) => (wanted && skill.name.toLowerCase().includes(wanted) ? 0 : 1);
    return offered.filter(fits).sort((a, b) => inName(a) - inName(b) || SORTS[sort](a, b));
  }, [offered, chosenAttribute, kind, elite, wanted, sort]);

  /** The newest one, so that the rows need not be drawn again after each change. */
  const take = useRef((_: Skill) => {});
  take.current = (skill) => {
    const changed = putSkill(game, member, slot, skill);
    change(changed);
    choose(nextEmpty(changed, slot));
  };
  const text = (value: string) => ({ value, text: capital(value) });
  const whose = from === OWN ? [profession, secondary].flatMap((it) => (it ? capital(it) : [])).join(" and ") : null;

  return (
    <section className="pane skills" aria-label="Skills">
      {isNarrow && (
        <div className="whose">
          <Choose
            label="Skills of"
            hidden
            value={String(at)}
            groups={[{ choices: team.members.map((it, index) => ({ value: String(index), text: it.name })) }]}
            choose={(value) => choose(slot, Number(value ?? 0))}
          />
          <Slots {...props} choose={choose} />
        </div>
      )}
      <AboutPlace {...props} />
      <div className="head filters">
        <h2>Skills</h2>
        <small aria-live="polite">
          {shown.length}
          {whose && ` for ${whose}`}
        </small>
        <label className="search">
          <span className="unseen">Search skills</span>
          <input type="search" placeholder="Name or effect" value={search} onInput={(event) => setSearch(event.currentTarget.value)} />
        </label>
        <label className="check">
          <input type="checkbox" checked={elite} onChange={(event) => setElite(event.currentTarget.checked)} />
          Elite only
        </label>
        <Choose
          label="Skills for"
          hidden
          value={from}
          groups={[
            {
              choices: [
                { value: OWN, text: "Own professions" },
                { value: ALL, text: "Everybody" },
                { value: PVE, text: "Only for PvE" },
              ],
            },
            { name: "Professions", choices: game.facts.professions.map((it) => text(it.name)) },
          ]}
          choose={(value) => setFrom(value ?? OWN)}
        />
        <Choose label="Attribute" hidden value={chosenAttribute} none="All attributes" groups={[{ choices: attributes.map(text) }]} choose={setAttribute} />
        <Choose label="Type" hidden value={kind} none="All types" groups={[{ choices: KINDS.map(text) }]} choose={setKind} />
        {isNarrow && (
          <Choose
            label="Sort by"
            hidden
            value={sort}
            groups={[{ choices: Object.keys(SORTS).map((it) => ({ value: it, text: `By ${it.toLowerCase()}` })) }]}
            choose={(it) => setSort((it as Sort | null) ?? "Name")}
          />
        )}
      </div>
      <div className="heads">
        {(Object.keys(SORTS) as Sort[]).map((it) => (
          <button key={it} type="button" className={`bare ${it.toLowerCase()}`} aria-pressed={it === sort} title={`Sort by ${it.toLowerCase()}`} onClick={() => setSort(it)}>
            {it}
          </button>
        ))}
        <span className="does">What it does</span>
      </div>
      <ul className="list">
        {shown.map((skill) => (
          <Row
            key={skill.id}
            game={game}
            skill={skill}
            place={member.skills.indexOf(skill.id)}
            rank={game.rankFor(skill.attribute, numbers, team)}
            card={{ numbers, team }}
            take={take}
          />
        ))}
        {shown.length === 0 && <li className="quiet none">No skill is like that. Take away a filter, or search for another word.</li>}
      </ul>
    </section>
  );
}

const PAID = ["upkeep", "sacrifice", "overcast", "adrenaline"] as const;

interface RowProps {
  game: Game;
  skill: Skill;
  /** On the bar, or -1. */
  place: number;
  rank: number;
  card: { numbers: Numbers; team: Team };
  take: { current: (skill: Skill) => void };
}

const Row = memo(
  function Row({ game, skill, place, card, take }: RowProps) {
    const box = useRef<HTMLButtonElement>(null);
    const isSeen = useSeen(box);
    const prices: Prices = useWiki(skill.name, isSeen)?.costs ?? skill;
    return (
      <li>
        <button
          ref={box}
          type="button"
          className={place >= 0 ? "taken" : ""}
          draggable
          {...hint(() => <SkillCard game={game} skill={skill} {...card} />)}
          onClick={() => take.current(skill)}
          onDragStart={(event) => event.dataTransfer?.setData(DRAGGED, JSON.stringify({ skill: skill.id, from: null } satisfies Dragged))}
        >
          <SkillPicture game={game} id={skill.id} />
          <span className="name">{skill.name}</span>
          <span className="attribute">{skill.attribute ?? (skill.profession ? capital(skill.profession) : "Everybody")}</span>
          <span className="does">{isSeen && <SkillWords game={game} skill={skill} {...card} />}</span>
          <span className="prices">
            <span className="number energy">
              <CostList prices={prices} of={PAID} />
              <span className="paid">{prices.energy || ""}</span>
            </span>
            <span className="number cast">{prices.activation || ""}</span>
            <span className="number recharge">{prices.recharge || ""}</span>
          </span>
          <span className="put">{place >= 0 ? `on place ${place + 1}` : "Put on"}</span>
        </button>
      </li>
    );
  },
  // The words only change with the rank
  (a, b) => a.skill === b.skill && a.place === b.place && a.rank === b.rank,
);
