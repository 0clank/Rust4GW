// Who and what is on a map, for somebody who walks past: foes and NPCs, each at the places where they were recorded, and the exits.

import type { Shape } from "../cinema/cast";
import { kindOf } from "../database/words";
import { WAYS } from "../map-viewer/ways";
import type { Point } from "../site/board";
import type { FoeOf, MapOf, NpcOf } from "../site/data";
import { linkTo, nameOfMap, type Mode } from "../site/now";
import { capital } from "../site/words";

export interface Person {
  name: string;
  isFoe: boolean;
  isBoss: boolean;
  shape: Shape;
  /** "Boss, level 28, ritualist", "Collector" */
  words: string;
  /** Its page in the database. */
  link: string;
  x: number;
  y: number;
}

/** A way to the next map. */
export interface Exit {
  name: string;
  /** The number of the map behind it, and where one comes out there. */
  to: number;
  there: Point;
  x: number;
  y: number;
}

/** The circle on the compass in which foes notice somebody, and how far the compass reaches. crates/gw-core/src/range.rs */
export const [DANGER, COMPASS] = [1_012, 5_000];
/** An NPC that was recorded twice so near is the same one, a step farther. */
const SAME = 400;

/** Foes of the mode, or those of the other one if nobody recorded any in it. */
export function peopleOn(map: number, foes: readonly FoeOf[], npcs: readonly NpcOf[], mode: Mode): Person[] {
  const all: Person[] = [];
  const isHere = (wanted: 0 | 1) => foes.some(({ spots }) => spots.some(([on, hard]) => on === map && hard === wanted));
  const wanted = mode === "hard" ? 1 : 0;
  const hard = isHere(wanted) ? wanted : wanted === 1 ? 0 : 1;
  for (const { slug, name, profession, boss, spots } of foes) {
    for (const [on, isHard, level, x, y] of spots) {
      if (on !== map || isHard !== hard) continue;
      const words = capital([boss ? "boss" : "", `level ${level}`, profession ?? ""].filter(Boolean).join(", "));
      all.push({ name, isFoe: true, isBoss: boss, shape: (profession ?? "nobody") as Shape, words, link: linkTo("foes", slug), x, y });
    }
  }
  for (const npc of npcs) {
    const own: Person[] = [];
    for (const [on, x, y] of npc.spots) {
      if (on !== map || own.some((it) => Math.hypot(it.x - x, it.y - y) < SAME)) continue;
      own.push({ name: npc.name, isFoe: false, isBoss: false, shape: (npc.profession ?? "nobody") as Shape, words: kindOf(npc).one, link: linkTo("npcs", npc.slug), x, y });
    }
    all.push(...own);
  }
  return all;
}

/** Only to maps whose ground is known. */
export function exitsOf(map: number, maps: ReadonlyMap<number, MapOf>): Exit[] {
  return (WAYS.get(map) ?? []).flatMap(({ to, x, y, there }) => {
    const next = maps.get(to);
    return next?.hasGround ? [{ name: nameOfMap(next), to, there, x, y }] : [];
  });
}
