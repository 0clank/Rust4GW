// The small pieces that the whole page is made of: skills with their pictures, costs, bars, and the card beside the mouse.

import type { ComponentChildren, TargetedFocusEvent, TargetedPointerEvent } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { SkillTile, useSeen } from "../site/ui";
import type { Effect, Grows, Skill } from "./facts";
import { type Game, type Numbers, type Sum } from "./numbers";
import { capital } from "../site/words";
import type { Team } from "./team";
import { askWiki, atRank, COSTS, piecesOf, type Cost, type Described } from "../site/wiki";

const SIGNS = {
  energy: "M8 1.5C5.5 5.2 3.6 7.6 3.6 10a4.4 4.4 0 0 0 8.8 0C12.4 7.6 10.500 5.200 8 1.500Z",
  adrenaline: "M9.500 1 3 9h4l-1 6 7-8.500H8.800Z",
  activation: "M3.500 1.500h9v2L9 8l3.500 4.500v2h-9v-2L7 8 3.500 3.500Z",
  recharge: "M8 2.500a5.500 5.500 0 1 0 5.500 5.500h-2A3.500 3.500 0 1 1 8 4.500V7l4.500-3.500L8 0Z",
  sacrifice: "M8 14.500 2.300 8.600a3.600 3.600 0 0 1 5.100-5.100l.6.6.6-.6a3.600 3.600 0 0 1 5.100 5.100Z",
  overcast: "M8 1 15 14.500H1ZM7.200 6v4h1.600V6Zm0 5.200v1.600h1.600v-1.600Z",
  upkeep: "M2 5.500 8 1l6 4.500v3L8 4 2 8.500Zm0 6L8 7l6 4.500v3L8 10l-6 4.500Z",
} as const satisfies Record<Cost, string>;

export function Sign({ of }: { of: Cost }) {
  return (
    <svg class={`sign ${of}`} viewBox="0 0 16 16" aria-hidden="true">
      <path d={SIGNS[of]} fill-rule="evenodd" />
    </svg>
  );
}

/** What the wiki says about a skill, as soon as it is there. It is only asked once `isSeen`. */
export function useWiki(name: string, isSeen = true): Described | null {
  const [known, setKnown] = useState<{ name: string; said: Described | null } | null>(null);
  useEffect(() => {
    if (!isSeen) return;
    let isGone = false;
    void askWiki(name).then((said) => {
      if (!isGone) setKnown({ name, said });
    });
    return () => {
      isGone = true;
    };
  }, [name, isSeen]);
  return known?.name === name ? known.said : null;
}

const WORDS: Record<Cost, string> = {
  upkeep: "Energy regeneration while it lasts",
  sacrifice: "Sacrifice",
  overcast: "Overcast",
  adrenaline: "Adrenaline",
  energy: "Energy",
  activation: "Seconds to use it",
  recharge: "Seconds to recharge",
};

/** From the wiki, and until it has answered from the database. */
export type Prices = Partial<Record<Cost, string | number | null>>;

export function CostList({ prices, of = COSTS }: { prices: Prices; of?: readonly Cost[] }) {
  return of
    .filter((it) => prices[it])
    .map((it) => {
      const value = `${prices[it]}${it === "sacrifice" ? "%" : ""}`;
      return (
        <span key={it} title={`${WORDS[it]}: ${value}`}>
          <Sign of={it} />
          {value}
        </span>
      );
    });
}

/** What it costs to use a skill, and how long it takes. */
export function Costs({ skill }: { skill: Skill }) {
  const box = useRef<HTMLSpanElement>(null);
  const isSeen = useSeen(box);
  return (
    <span class="costs" ref={box}>
      <CostList prices={useWiki(skill.name, isSeen)?.costs ?? skill} />
    </span>
  );
}

export function SkillPicture({ game, id }: { game: Game; id: number }) {
  const skill = game.skills.get(id);
  return <SkillTile name={id === 0 ? "" : game.skillName(id)} profession={skill?.profession ?? null} elite={skill?.elite === true} />;
}

const valueAt = (grows: Grows, rank: number) =>
  Array.isArray(grows) ? grows[Math.min(Math.max(rank, 0), grows.length - 1)]! : grows;

function EffectLine({ effect, rank }: { effect: Effect; rank: number }) {
  const parts = effect.text.split(/\{(\w+)\}/);
  return (
    <li>
      {parts.map((part, at) => {
        const grows = at % 2 === 1 ? effect.numbers[part] : undefined;
        if (grows === undefined) return part;
        return <b key={at}>{valueAt(grows, rank)}</b>;
      })}
    </li>
  );
}

/** What a skill does, with the numbers at the rank of the member. In the words of the wiki if they can be had. */
export function SkillWords({ game, skill, numbers, team }: { game: Game; skill: Skill; numbers: Numbers; team: Team }) {
  const words = useWiki(skill.name)?.words;
  const rank = game.rankFor(skill.attribute, numbers, team);
  if (words) {
    return (
      <p class="words">
        {piecesOf(words).map((piece, at) =>
          typeof piece === "string" ? piece : <b key={at}>{atRank(piece, rank)}</b>,
        )}
      </p>
    );
  }
  return (
    <ul class="words">
      {skill.effects.map((effect, at) => (
        <EffectLine key={at} effect={effect} rank={effect.attribute ? game.rankFor(effect.attribute, numbers, team) : rank} />
      ))}
    </ul>
  );
}

/** What kind of skill it is, and the attribute that it goes by with its rank. */
export function KindLine({ game, skill, numbers, team }: { game: Game; skill: Skill; numbers: Numbers; team: Team }) {
  const kind = useWiki(skill.name)?.kind || (skill.elite ? `Elite ${skill.type}` : capital(skill.type));
  const attribute = skill.attribute ? `${skill.attribute} ${game.rankFor(skill.attribute, numbers, team)}` : "No attribute";
  return (
    <p class="quiet">
      {kind}
      {skill.pveOnly && ", only for PvE"}. {attribute}
    </p>
  );
}

export function SkillCard(props: { game: Game; skill: Skill; numbers: Numbers; team: Team }) {
  return (
    <div class="card">
      <h4>{props.skill.name}</h4>
      <KindLine {...props} />
      <Costs skill={props.skill} />
      <SkillWords {...props} />
    </div>
  );
}

interface Hint {
  beside: DOMRect;
  content: ComponentChildren;
}
let show: (hint: Hint | null) => void = () => {};

/** What it was about may be gone. */
export const closeHint = () => show(null);

/** Shows more about something while the mouse is on it or while it has the focus. */
export function hint(content: () => ComponentChildren) {
  const open = (on: EventTarget) => show({ beside: (on as Element).getBoundingClientRect(), content: content() });
  return {
    onPointerEnter: (event: TargetedPointerEvent<Element>) => {
      if (event.pointerType === "mouse") open(event.currentTarget);
    },
    onPointerLeave: () => show(null),
    onPointerDown: () => show(null),
    // A finger cannot stay on it. Buttons do something else then
    onPointerUp: (event: TargetedPointerEvent<Element>) => {
      if (event.pointerType !== "mouse" && !(event.currentTarget instanceof HTMLButtonElement)) open(event.currentTarget);
    },
    onFocus: (event: TargetedFocusEvent<Element>) => {
      if (event.currentTarget.matches(":focus-visible")) open(event.currentTarget);
    },
    onBlur: () => show(null),
  };
}

const GAP = 8;

export function HintLayer() {
  const [now, setNow] = useState<Hint | null>(null);
  const box = useRef<HTMLDivElement>(null);
  show = setNow;
  useEffect(() => {
    const close = () => setNow(null);
    addEventListener("scroll", close, true);
    addEventListener("pointerdown", close, true);
    return () => {
      removeEventListener("scroll", close, true);
      removeEventListener("pointerdown", close, true);
    };
  }, []);
  useLayoutEffect(() => {
    const own = box.current;
    if (!now || !own) return;
    const place = () => {
      const { width, height } = own.getBoundingClientRect();
      const { beside } = now;
      const isRight = beside.right + GAP + width <= innerWidth;
      const isLeft = beside.left - GAP - width >= 0;
      const x = isRight ? beside.right + GAP : isLeft ? beside.left - GAP - width : GAP;
      // Without room beside it, it goes above or below
      const below = beside.bottom + GAP + height <= innerHeight ? beside.bottom + GAP : beside.top - GAP - height;
      const y = isRight || isLeft ? beside.top : below;
      own.style.transform = `translate(${Math.round(x)}px, ${Math.round(Math.max(GAP, Math.min(y, innerHeight - height - GAP)))}px)`;
    };
    place();
    // The words of the wiki may come later
    const watch = new ResizeObserver(place);
    watch.observe(own);
    return () => watch.disconnect();
  }, [now]);
  return now && <div class="hint" role="tooltip" ref={box}>{now.content}</div>;
}

export function SumCard({ name, sum }: { name: string; sum: Sum }) {
  return (
    <table class="card sum">
      <caption>{name}</caption>
      <tbody>
        {sum.parts.map((part, at) => (
          <tr key={at}>
            <td>{part.from}</td>
            <td>{part.points > 0 && at > 0 ? `+${part.points}` : part.points}</td>
          </tr>
        ))}
        <tr class="total">
          <td>Together</td>
          <td>{sum.total}</td>
        </tr>
      </tbody>
    </table>
  );
}

interface Choice {
  value: string;
  text: string;
}

/** A list to choose from, in groups. An empty value stands for nothing. */
export function Choose(props: {
  label: string;
  value: string | null;
  none?: string;
  groups: { name?: string; choices: Choice[] }[];
  choose: (value: string | null) => void;
  hidden?: boolean;
  disabled?: boolean;
}) {
  const { label, value, none, groups, choose } = props;
  const known = value === null || groups.some((it) => it.choices.some((own) => own.value === value));
  const option = ({ value, text }: Choice) => (
    <option key={value} value={value}>
      {text}
    </option>
  );
  return (
    <label class="choose">
      <span class={props.hidden ? "unseen" : ""}>{label}</span>
      <select
        value={value ?? ""}
        disabled={props.disabled}
        class={value === null ? "none" : ""}
        onChange={(event) => choose(event.currentTarget.value || null)}
      >
        {none !== undefined && <option value="">{none}</option>}
        {!known && <option value={value!}>{value}</option>}
        {groups
          .filter((it) => it.choices.length > 0)
          .map((group) =>
            group.name ? (
              <optgroup key={group.name} label={group.name}>
                {group.choices.map(option)}
              </optgroup>
            ) : (
              group.choices.map(option)
            ),
          )}
      </select>
    </label>
  );
}

/** A number with a bar behind it, for columns that are compared. */
export function Amount({ value, most, text }: { value: number; most: number; text: ComponentChildren }) {
  return (
    <span class="amount">
      <span class="bar" style={{ width: `${most > 0 ? Math.max(0, Math.min(100, (100 * value) / most)) : 0}%` }} />
      <span class="value">{text}</span>
    </span>
  );
}

export { Icon, Menu, useNarrow } from "../site/ui";
