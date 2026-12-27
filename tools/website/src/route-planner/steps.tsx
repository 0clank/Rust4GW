// The list of steps, and what the chosen one does with all its options.

import type { ComponentChildren } from "preact";
import type { Game } from "../build-editor/numbers";
import type { Team } from "../build-editor/team";
import { Icon, Sign, SkillTile } from "../site/ui";
import { ABOUT, aboutOf, NAMES, pointOf, RANGE_NAMES, signOf, skillOf, titleOf, wordsOfRange } from "./words";
import { RANGES, type OfSkill, type Part, type Range, type Step, type Way } from "./way";

/** Percent of the health, for a new wish to be healed. */
const HEAL_BELOW = 50;
const WAIT_FOR = 30;

export function StepList(props: { game: Game; way: Way; start: string | null; chosen: number | null; choose: (step: number) => void }) {
  const { game, way, start, chosen } = props;
  return (
    <ol class="steps">
      {way.steps.map((step, at) => (
        <li key={at}>
          <button type="button" aria-pressed={at === chosen} onClick={() => props.choose(at)}>
            <i>{at + 1}</i>
            <span>
              <b>{titleOf(step, at === 0, start)}</b>
              <small>{aboutOf(game, way.team, step)}</small>
            </span>
            <Sign of={signOf(step)} size={17} />
          </button>
        </li>
      ))}
    </ol>
  );
}

const Option = ({ on, change, children }: { on: boolean; change: (on: boolean) => void; children: ComponentChildren }) => (
  <label class="check">
    <input type="checkbox" checked={on} onChange={(event) => change(event.currentTarget.checked)} />
    <span>{children}</span>
  </label>
);

function Amount(props: { label: string; value: number; least: number; most: number; step?: number; change: (value: number) => void }) {
  return (
    <input
      class="amount"
      type="number"
      inputmode="decimal"
      aria-label={props.label}
      min={props.least}
      max={props.most}
      step={props.step ?? 1}
      value={props.value}
      onChange={(event) => {
        const { value, valueAsNumber } = event.currentTarget;
        if (value !== "" && Number.isFinite(valueAsNumber)) props.change(Math.min(props.most, Math.max(props.least, valueAsNumber)));
        else event.currentTarget.value = String(props.value);
      }}
    />
  );
}

function RangePick({ label, value, change }: { label: string; value: Range; change: (range: Range) => void }) {
  const isOwn = typeof value === "number";
  return (
    <select aria-label={label} value={String(value)} onChange={(event) => change(event.currentTarget.value in RANGES ? (event.currentTarget.value as Range) : value)}>
      {isOwn && <option value={String(value)}>{value}</option>}
      {RANGE_NAMES.map((it) => (
        <option key={it} value={it}>
          {wordsOfRange(it)}, {RANGES[it]}
        </option>
      ))}
    </select>
  );
}

/** The skills of a member. A click takes one. */
function Bar({ game, team, who, slot, take }: { game: Game; team: Team; who: number; slot?: number; take: (slot: number) => void }) {
  return (
    <span class="skill-bar">
      {(team.members[who]?.skills ?? []).map((id, at) => {
        const skill = game.skills.get(id);
        const name = skill?.name ?? "Empty slot";
        return (
          <button key={at} type="button" class="bare" disabled={!skill} aria-pressed={slot === undefined ? undefined : at + 1 === slot} aria-label={name} title={name} onClick={() => take(at + 1)}>
            <SkillTile name={skill?.name ?? ""} profession={skill?.profession ?? null} elite={skill?.elite ?? false} />
          </button>
        );
      })}
    </span>
  );
}

/** Whoever is not in the team any more has no skills that a step could use. */
const nameOf = (team: Team, who: number) => (who === 0 ? "You" : (team.members[who]?.name ?? `Hero ${who}`));

interface OfPart<P extends Part> {
  game: Game;
  team: Team;
  part: P;
  change: (part: P) => void;
}

function SkillPart({ game, team, part, change }: OfPart<OfSkill>) {
  const { who, foe, wait, force, onYou, after } = part;
  const without = (key: "foe" | "wait" | "force" | "onYou" | "after"): OfSkill => {
    const { [key]: _, ...others } = part;
    return others;
  };
  return (
    <>
      <Bar game={game} team={team} who={who} slot={part.slot} take={(slot) => change({ ...part, slot })} />
      {who === 0 ? (
        <>
          <Option on={wait !== undefined} change={(on) => change(on ? { ...without("force"), wait: WAIT_FOR } : without("wait"))}>
            Wait until it is recharged
          </Option>
          <Option on={force === true} change={(on) => change(on ? { ...without("wait"), force: true } : without("force"))}>
            Try again until it has worked
          </Option>
          {foe && (
            <Option on change={() => change(without("foe"))}>
              On the foe nearest to {pointOf(foe)}
            </Option>
          )}
        </>
      ) : (
        <>
          <Option on={onYou === true} change={(on) => change(on ? { ...part, onYou: true } : without("onYou"))}>
            On you
          </Option>
          <Option on={after !== undefined} change={(on) => change(on ? { ...part, after: 0 } : without("after"))}>
            Go on at once
            {after !== undefined && (
              <>
                , the hero uses it after <Amount label="Seconds until the hero uses it" value={after} least={0} most={600} step={0.5} change={(after) => change({ ...part, after })} /> s
              </>
            )}
          </Option>
        </>
      )}
    </>
  );
}

function PartOptions({ game, team, part, change }: OfPart<Part>) {
  switch (part.do) {
    case "skill":
      return <SkillPart game={game} team={team} part={part} change={change} />;
    case "walk": {
      const { heal, within, ...plain } = part;
      const first = team.members[0]?.skills.findIndex((it) => it !== 0) ?? -1;
      return (
        <>
          <Option on={heal !== undefined} change={(on) => change(on ? { ...part, heal: { slot: Math.max(1, first + 1), below: HEAL_BELOW } } : { ...plain, ...(within === undefined ? {} : { within }) })}>
            Heal on the way
            {heal && (
              <>
                {" "}
                below <Amount label="Percent of your health" value={heal.below} least={1} most={99} change={(below) => change({ ...part, heal: { ...heal, below: Math.round(below) } })} /> % with
              </>
            )}
          </Option>
          {heal && <Bar game={game} team={team} who={0} slot={heal.slot} take={(slot) => change({ ...part, heal: { ...heal, slot } })} />}
          <Option on={within !== undefined} change={(on) => change(on ? { ...part, within: 2 } : { ...plain, ...(heal ? { heal } : {}) })}>
            Stop exactly on the point
          </Option>
          {part.points.length > 1 && (
            <button type="button" class="ghost" onClick={() => change({ ...part, points: part.points.slice(0, -1) })}>
              <Icon of="minus" />
              Take away the last of {part.points.length} points
            </button>
          )}
        </>
      );
    }
    case "pull":
    case "among":
      return (
        <label class="with-field">
          Foes within
          <RangePick label="Range of the circle" value={part.range} change={(range) => change({ ...part, range })} />
        </label>
      );
    case "fight": {
      const { range, ...plain } = part;
      return (
        <>
          <Option on={range !== undefined} change={(on) => change(on ? { ...part, range: "earshot" } : plain)}>
            Only foes in a circle
          </Option>
          {range !== undefined && <RangePick label="Range of the circle" value={range} change={(range) => change({ ...part, range })} />}
        </>
      );
    }
    case "wait": {
      const { seconds } = part;
      const time = <Amount label="Seconds" value={seconds} least={0} most={600} step={0.5} change={(seconds) => change({ ...part, seconds })} />;
      return (
        <>
          <label class="with-field">
            {part.until === undefined && part.while === undefined ? "For" : "At most"} {time} s
          </label>
          <Option on={part.until !== undefined} change={(on) => change({ do: "wait", seconds, ...(on ? { until: "nearby" } : {}) })}>
            Until all foes are close to you
          </Option>
          {part.until !== undefined && <RangePick label="How close" value={part.until} change={(until) => change({ ...part, until })} />}
          <Option on={part.while !== undefined} change={(on) => change({ do: "wait", seconds, ...(on ? { while: "nearby" } : {}) })}>
            Until no foe is close any more
          </Option>
          {part.while !== undefined && <RangePick label="How close" value={part.while} change={(own) => change({ ...part, while: own })} />}
        </>
      );
    }
    case "loot":
      return (
        <label class="with-field">
          Look around <Amount label="Times" value={part.rounds} least={1} most={20} change={(rounds) => change({ ...part, rounds: Math.round(rounds) })} /> times
        </label>
      );
    default:
      return null;
  }
}

export interface PanelProps {
  game: Game;
  way: Way;
  at: number;
  start: string | null;
  change: (step: Step) => void;
  add: (part: Part) => void;
  remove: () => void;
  /** To the place before it, or after it. */
  shift: (by: -1 | 1) => void;
}

/** The chosen step. */
export function Panel({ game, way, at, start, change, add, remove, shift }: PanelProps) {
  const { team, steps } = way;
  const step = steps[at]!;
  const withPart = (index: number, part: Part | null): Step => ({ ...step, parts: step.parts.flatMap((it, own) => (own === index ? (part ? [part] : []) : [it])) });
  return (
    <section class="step-panel" aria-label={`Step ${at + 1}`}>
      <div class="step-name">
        <b>Step {at + 1}</b>
        <input aria-label="Name of the step" placeholder={titleOf({ ...step, name: "" }, at === 0, start)} value={step.name} maxlength={80} onChange={(event) => change({ ...step, name: event.currentTarget.value.trim() })} />
        <button type="button" class="icon-only ghost" aria-label="Earlier" title="Earlier" disabled={at === 0} onClick={() => shift(-1)}>
          <Icon of="up" />
        </button>
        <button type="button" class="icon-only ghost" aria-label="Later" title="Later" disabled={at === steps.length - 1} onClick={() => shift(1)}>
          <Icon of="down" />
        </button>
        <button type="button" class="icon-only ghost" aria-label="Delete this step" title="Delete this step" onClick={remove}>
          <Icon of="close" />
        </button>
      </div>
      {step.parts.map((part, index) => (
        <div key={index} class="step-part">
          <p>
            <b>{part.do === "skill" ? `${nameOf(team, part.who)}: ${skillOf(game, team, part).name}` : NAMES[part.do]}</b>
            {step.parts.length > 1 && (
              <button type="button" class="bare quiet" aria-label="Take it out of this step" title="Take it out of this step" onClick={() => change(withPart(index, null))}>
                <Icon of="close" />
              </button>
            )}
          </p>
          {part.do !== "skill" && step.parts.length === 1 && <p class="quiet">{ABOUT[part.do]}</p>}
          <PartOptions game={game} team={team} part={part} change={(it) => change(withPart(index, it))} />
        </div>
      ))}
      <div class="step-more">
        <p class="quiet">Then use in this step</p>
        {team.members.map((_, who) => (
          <div key={who}>
            <span>{nameOf(team, who)}</span>
            <Bar game={game} team={team} who={who} take={(slot) => add({ do: "skill", who, slot })} />
          </div>
        ))}
        <div class="line">
          <button type="button" onClick={() => add({ do: "wait", seconds: 2 })}>
            <Sign of="clock" size={14} />
            Wait
          </button>
          <button type="button" onClick={() => add({ do: "loot", rounds: 3 })}>
            <Sign of="bag" size={14} />
            Loot
          </button>
        </div>
      </div>
    </section>
  );
}
