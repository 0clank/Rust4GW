// What all parts of the page with the details need: names, numbers with how much they vary, and tables.

import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import type { Owner, Part } from "./events";
import type { Game } from "./numbers";
import { clock, listOf, number, tenths, type Fight } from "./runs";
import { EMPTY_EFFECT, type EffectOn, type Mean } from "./sums";
import type { Team } from "./team";
import { Amount, SkillPicture } from "./ui";
import { kindOfEffect } from "./words";

/** What every part of the page is about. */
export interface About {
  game: Game;
  team: Team;
  /** One for each run that is looked at. */
  parts: Part[];
  /** The member that is looked at, or everybody. */
  who: number | null;
  look: (who: number | null) => void;
}

export const nameOfFight = (fight: Fight) => `${clock(fight.from)}, ${Math.round((fight.to - fight.from) / 1_000)} s, ${listOf(fight.killed, 2)} killed`;

export const nameOf = (team: Team, owner: Owner) => (owner.is === "member" ? (team.members[owner.member]?.name ?? "Somebody") : owner.name);

/** The name of an effect or a skill. Food is known by what gives it. */
export const nameOfEffect = (game: Game, { skill, condition }: { skill: number; condition: string | null }) =>
  condition ?? game.consumables.get(skill)?.item ?? game.skillName(skill);

/** `none` stands for it if it is no skill. `from` is whoever has used it, if that is worth to be said. */
export function SkillName({ game, id, none, from }: { game: Game; id: number; none: string; from?: string | null }) {
  return (
    <span class="skill">
      {id !== 0 && <SkillPicture game={game} id={id} />}
      {id === 0 ? none : nameOfEffect(game, { skill: id, condition: null })}
      {from && <span class="quiet">from {from}</span>}
    </span>
  );
}

export const percent = (value: number) => `${Math.round(value)}%`;

/** The mean, and how far runs are from it if that can be seen. */
export function words<K extends string>(it: Mean<unknown, K>, of: K, show: (value: number) => string = number): ComponentChildren {
  const mean = it.mean[of];
  if (mean === null || (mean === 0 && it.spread[of] === 0)) return "";
  const spread = show(it.spread[of]);
  return (
    <>
      {show(mean)}
      {spread !== show(0) && <span class="spread"> ±{spread}</span>}
    </>
  );
}

/** A column with a number. */
export function Cell<K extends string>(props: { it: Mean<unknown, K>; of: K; show?: (value: number) => string }) {
  return <td class="number">{words(props.it, props.of, props.show)}</td>;
}

export function BarCell<K extends string>(props: { it: Mean<unknown, K>; of: K; most: number; show?: (value: number) => string }) {
  const { it, of, most, show } = props;
  return (
    <td>
      <Amount value={it.mean[of] ?? 0} most={most} text={words(it, of, show)} />
    </td>
  );
}

export const mostOf = <K extends string>(rows: Mean<unknown, K>[], of: K) => Math.max(1, ...rows.map((it) => it.mean[of] ?? 0));
export const byMost =
  <K extends string>(of: K) =>
  (a: Mean<unknown, K>, b: Mean<unknown, K>) =>
    (b.mean[of] ?? 0) - (a.mean[of] ?? 0);

const FIRST = 25;

/** The first rows of a long table, until somebody wants all. */
export function useSome<T>(all: T[]): [T[], ComponentChildren] {
  const [isAll, setAll] = useState(false);
  const more = all.length > FIRST && (
    <button type="button" class="plain" onClick={() => setAll(!isAll)}>
      {isAll ? "Show fewer" : `Show all ${all.length}`}
    </button>
  );
  return [isAll ? all : all.slice(0, FIRST), more];
}

export type EffectRow = Mean<EffectOn, keyof typeof EMPTY_EFFECT>;

/** "Gwen with Shatter Hex 60%, Norgu 40%" */
export function sourcesOf(game: Game, team: Team, { by, condition }: EffectOn): string {
  const all = [...by.values()].sort((a, b) => b.time - a.time);
  const time = all.reduce((sum, it) => sum + it.time, 0);
  const own = all.slice(0, 3).map((it) => {
    const how = condition && it.skill !== 0 ? ` with ${game.skillName(it.skill)}` : "";
    const part = all.length > 1 ? ` ${percent((100 * it.time) / Math.max(1, time))}` : "";
    return `${nameOf(team, it.owner)}${how}${part}`;
  });
  return all.length > 3 ? `${own.join(", ")} and ${all.length - 3} more` : own.join(", ");
}

/** What was on somebody, as a list with everything that is known about it. */
export function EffectList({ game, team, rows, none }: { game: Game; team: Team; rows: EffectRow[]; none: string }) {
  const [some, more] = useSome(rows.toSorted(byMost("up")));
  if (rows.length === 0) return <p class="quiet">{none}</p>;
  return (
    <>
      <table class="each">
        <thead>
          <tr>
            <th>Effect</th>
            <th>Kind</th>
            <th>Up, in parts of the time in fights</th>
            <th class="number">Times</th>
            <th class="number">Seconds each time</th>
            <th>From</th>
          </tr>
        </thead>
        <tbody>
          {some.map((it) => (
            <tr key={it.key}>
              <td>{it.of.condition ? <b>{it.of.condition}</b> : <SkillName game={game} id={it.of.skill} none="Something" />}</td>
              <td>{kindOfEffect(game, it.of)}</td>
              <BarCell it={it} of="up" most={100} show={percent} />
              <Cell it={it} of="times" />
              <Cell it={it} of="lasted" show={tenths} />
              <td class="quiet">{sourcesOf(game, team, it.of)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {more}
    </>
  );
}
