// The skill bar of a member, and the list of all skills to fill it from.

import { useDeferredValue } from "preact/compat";
import { useMemo, useState } from "preact/hooks";
import type { Skill } from "./facts";
import { capital, type Game, type Numbers } from "./numbers";
import { putSkill } from "./rules";
import { SLOTS, type Member, type Team } from "./team";
import { Choose, Costs, hint, kindOf, SkillCard, SkillPicture, SkillWords } from "./ui";

const DRAGGED = "application/x-build-editor";
type Dragged = { skill: number } | { slot: number };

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

export function Bar(props: Props & { slot: number; choose: (slot: number) => void }) {
  const { game, team, member, numbers, change, slot, choose } = props;
  const [over, setOver] = useState<number | null>(null);
  const skill = game.skills.get(member.skills[slot]!);

  const drop = (event: DragEvent, to: number) => {
    setOver(null);
    const data = event.dataTransfer?.getData(DRAGGED);
    if (!data) return;
    event.preventDefault();
    const dragged = JSON.parse(data) as Dragged;
    if ("slot" in dragged) change(swapped(member, dragged.slot, to));
    else {
      const own = game.skills.get(dragged.skill);
      if (own) change(putSkill(game, member, to, own));
    }
    choose(to);
  };
  const clear = (at: number) => change({ ...member, skills: member.skills.map((id, own) => (own === at ? 0 : id)) });

  return (
    <section class="skillbar" aria-label="Skill bar">
      <div class="slots">
        {member.skills.map((id, at) => {
          const own = game.skills.get(id);
          const card = own && hint(() => <SkillCard game={game} skill={own} numbers={numbers} team={team} />);
          return (
            <button
              key={at}
              type="button"
              class={`slot ${over === at ? "over" : ""}`}
              aria-pressed={at === slot}
              aria-label={`Place ${at + 1}: ${id === 0 ? "empty" : game.skillName(id)}`}
              draggable={id !== 0}
              {...card}
              onClick={() => choose(at)}
              onContextMenu={(event) => {
                event.preventDefault();
                clear(at);
              }}
              onKeyDown={(event) => {
                if (event.key === "Delete" || event.key === "Backspace") clear(at);
                const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
                const to = at + step;
                if (step === 0 || to < 0 || to >= SLOTS) return;
                event.preventDefault();
                if (event.altKey) change(swapped(member, at, to));
                choose(to);
                const slots = event.currentTarget.parentElement!.children;
                (slots[to] as HTMLElement).focus();
              }}
              onDragStart={(event) => event.dataTransfer?.setData(DRAGGED, JSON.stringify({ slot: at } satisfies Dragged))}
              onDragOver={(event) => {
                if (!event.dataTransfer?.types.includes(DRAGGED)) return;
                event.preventDefault();
                setOver(at);
              }}
              onDragLeave={() => setOver(null)}
              onDrop={(event) => drop(event, at)}
            >
              <SkillPicture game={game} id={id} />
            </button>
          );
        })}
      </div>
      <div class="about">
        {skill ? (
          <>
            <div class="line">
              <h3>{skill.name}</h3>
              <Costs skill={skill} />
              <button type="button" class="plain" onClick={() => clear(slot)}>
                Take off
              </button>
            </div>
            <p class="quiet">
              {kindOf(skill)}
              {skill.attribute && `. ${skill.attribute} ${game.rankFor(skill.attribute, numbers, team)}`}
            </p>
            <SkillWords game={game} skill={skill} numbers={numbers} team={team} />
          </>
        ) : (
          <p>
            {member.skills[slot] === 0
              ? `Place ${slot + 1} is empty. Choose a skill from the list, or drag one here.`
              : `${game.skillName(member.skills[slot]!)} cannot be put on a bar outside of PvP.`}
          </p>
        )}
      </div>
    </section>
  );
}

/** Which skills the list shows: those of the member, of one profession, or all. */
const OWN = "own";
const ALL = "all";
const PVE = "pve";

const SORTS: Record<string, (a: Skill, b: Skill) => number> = {
  name: (a, b) => a.name.localeCompare(b.name),
  energy: (a, b) => (a.energy ?? 0) - (b.energy ?? 0) || a.name.localeCompare(b.name),
  recharge: (a, b) => (a.recharge ?? 0) - (b.recharge ?? 0) || a.name.localeCompare(b.name),
};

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

export function SkillList(props: Props & { slot: number; choose: (slot: number) => void }) {
  const { game, team, member, numbers, change, slot, choose } = props;
  const [from, setFrom] = useState(OWN);
  const [attribute, setAttribute] = useState<string | null>(null);
  const [kind, setKind] = useState<string | null>(null);
  const [elite, setElite] = useState(false);
  const [sort, setSort] = useState("name");
  const [search, setSearch] = useState("");
  const wanted = useDeferredValue(search).trim().toLowerCase();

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
    return offered.filter(fits).sort((a, b) => inName(a) - inName(b) || SORTS[sort]!(a, b));
  }, [offered, chosenAttribute, kind, elite, wanted, sort]);

  const take = (skill: Skill) => {
    const changed = putSkill(game, member, slot, skill);
    change(changed);
    choose(nextEmpty(changed, slot));
  };
  const text = (value: string) => ({ value, text: capital(value) });

  return (
    <section class="skills" aria-label="Skills">
      <div class="filters">
        <label class="search">
          <span class="unseen">Search skills</span>
          <input
            type="search"
            placeholder="Search by name or effect"
            value={search}
            onInput={(event) => setSearch(event.currentTarget.value)}
          />
        </label>
        <Choose
          label="Skills of"
          value={from}
          groups={[
            {
              choices: [
                { value: OWN, text: member.hero === null ? "Your professions" : `${member.name}'s professions` },
                { value: ALL, text: "Everybody" },
                { value: PVE, text: "Only for PvE" },
              ],
            },
            { name: "Professions", choices: game.facts.professions.map((it) => text(it.name)) },
          ]}
          choose={(value) => setFrom(value ?? OWN)}
        />
        <Choose
          label="Attribute"
          value={chosenAttribute}
          none="All"
          groups={[{ choices: attributes.map(text) }]}
          choose={setAttribute}
        />
        <Choose label="Type" value={kind} none="All" groups={[{ choices: KINDS.map(text) }]} choose={setKind} />
        <Choose label="Sort by" value={sort} groups={[{ choices: Object.keys(SORTS).map(text) }]} choose={(it) => setSort(it ?? "name")} />
        <label class="check">
          <input type="checkbox" checked={elite} onChange={(event) => setElite(event.currentTarget.checked)} />
          Only elite skills
        </label>
      </div>
      <p class="quiet found" aria-live="polite">
        {shown.length === 1 ? "1 skill" : `${shown.length} skills`}. A click puts one on place {slot + 1}.
      </p>
      <ul class="list">
        {shown.map((skill) => {
          const place = member.skills.indexOf(skill.id);
          return (
            <li key={skill.id}>
              <button
                type="button"
                class={place >= 0 ? "taken" : ""}
                draggable
                {...hint(() => <SkillCard game={game} skill={skill} numbers={numbers} team={team} />)}
                onClick={() => take(skill)}
                onDragStart={(event) =>
                  event.dataTransfer?.setData(DRAGGED, JSON.stringify({ skill: skill.id } satisfies Dragged))
                }
              >
                <SkillPicture game={game} id={skill.id} />
                <span class="name">
                  {skill.name}
                  <span class="quiet">
                    {skill.attribute ?? (skill.profession ? capital(skill.profession) : "Everybody")}
                    {place >= 0 && `, on place ${place + 1}`}
                  </span>
                </span>
                <Costs skill={skill} />
              </button>
            </li>
          );
        })}
      </ul>
      {shown.length === 0 && <p>No skill is like that. Take away a filter, or search for another word.</p>}
    </section>
  );
}
