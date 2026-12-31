// Where the camera looks. The whole way of the camera is worked out before the film begins, so it is smooth, and the same after a jump.

import { nowhere, type Actor, type Cast } from "./cast";
import type { Film } from "./film";
import type { Triple } from "./box";
import { stayAt, type Stay } from "./land";
import type { Moment, Scene } from "./story";

/** What the camera wants to see at a time. */
export interface Aim {
  at: Triple;
  /** From there to the edge of the picture, in units of the game. */
  reach: number;
  turn: number;
  tilt: number;
}

/** Milliseconds between two places of the way of the camera. */
const EACH = 250;
/** Within so many steps the way is evened out. */
const SMOOTH = 6;
/** Who is farther from the party than this does not belong to its fight. */
const FIGHT = 1_700;
const [LEAST, MOST] = [400, 1_150];
/** Turns in a second while there is a fight. */
const AROUND = 0.07;
/** The camera leaves the party for so long, for a boss or a gate far away. */
const AWAY = 2_600;
/** What is nearer than this is in the picture anyway. */
const NEAR = 1_500;

const TILT = { walk: 0.68, fight: 0.82, close: 0.5 };

export class Director {
  private readonly steps: Aim[] = [];
  private readonly cuts: { from: number; to: number; aim: (now: number) => Aim }[] = [];

  constructor(
    film: Film,
    private readonly cast: Cast,
    private readonly stays: readonly Stay[],
    scenes: readonly Scene[],
    moments: readonly Moment[],
    gateAt: (plane: number, now: number) => Triple | null,
    end: number,
  ) {
    this.plan(scenes, end);
    this.cut(film, moments, gateAt);
  }

  at(now: number): Aim {
    const cut = this.cuts.find((it) => now >= it.from && now < it.to);
    if (cut) return cut.aim(now);
    const part = Math.min(this.steps.length - 1, Math.max(0, now / EACH));
    const [a, b] = [this.steps[Math.floor(part)]!, this.steps[Math.min(this.steps.length - 1, Math.floor(part) + 1)]!];
    // After a jump of the party the camera jumps too
    if (Math.hypot(a.at[0] - b.at[0], a.at[1] - b.at[1]) > 1_200) return part % 1 < 0.5 ? a : b;
    const mix = (x: number, y: number) => x + (y - x) * (part % 1);
    return { at: [mix(a.at[0], b.at[0]), mix(a.at[1], b.at[1]), mix(a.at[2], b.at[2])], reach: mix(a.reach, b.reach), turn: mix(a.turn, b.turn), tilt: mix(a.tilt, b.tilt) };
  }

  /** Behind somebody. */
  follow(actor: Actor, now: number, place: Triple): Aim {
    const party = this.at(now);
    return { at: [place[0], place[1], place[2] + 60], reach: actor.isBoss ? 480 : 330, turn: party.turn, tilt: 0.55 };
  }

  /** Whether it looks away from the party for a moment. */
  isAway = (now: number) => this.cuts.some((it) => now >= it.from && now < it.to);

  private heightAt = (x: number, y: number, plane: number, now: number) => stayAt(this.stays, now).land.heightAt(x, y, plane);

  private plan(scenes: readonly Scene[], end: number) {
    const spot = nowhere();
    let turn = 0;
    let isFirst = true;
    const raw: Aim[] = [];
    for (let step = 0; step * EACH <= end; step++) {
      const now = step * EACH;
      const isFight = scenes.some((it) => now >= it.from && now <= it.to);
      const points: [x: number, y: number, z: number, weight: number][] = [];
      let [east, north] = [0, 0];
      const add = (actor: Actor, weight: number) => {
        const { x, y, plane, speed, heading } = actor.place(now, spot);
        points.push([x, y, this.heightAt(x, y, plane, now), weight]);
        if (actor.side !== "party") return;
        east += Math.cos(heading) * speed;
        north += Math.sin(heading) * speed;
      };
      const isUp = this.cast.party.some((it) => !it.isDead(now));
      for (const actor of this.cast.party) if (!isUp || !actor.isDead(now)) add(actor, 2);
      const middle = meanOf(points);
      if (isFight) {
        for (const actor of this.cast.everybody) {
          if (actor.side !== "foe" || !actor.isThere(now) || !actor.isAwake(now) || actor.isDead(now)) continue;
          const { x, y } = actor.place(now, spot);
          if (Math.hypot(x - middle[0], y - middle[1]) < FIGHT) add(actor, actor.isBoss ? 3 : 1);
        }
      }
      const at = points.length > 0 ? meanOf(points) : (raw.at(-1)?.at ?? [0, 0, 0]);
      const far = points.map(([x, y]) => Math.hypot(x - at[0], y - at[1])).sort((a, b) => a - b);
      const spread = far[Math.floor(far.length * 0.85)] ?? 0;
      const speed = Math.hypot(east, north) / Math.max(1, this.cast.party.length);
      // On the way it looks over the shoulders of the party, and in a fight it goes around it slowly
      const wanted = Math.PI / 2 - Math.atan2(north, east) + 0.35;
      if (isFirst && speed > 40) [turn, isFirst] = [wanted, false];
      if (isFight) turn += (AROUND * EACH) / 1_000;
      else if (speed > 40) turn += Math.max(-0.05, Math.min(0.05, between(turn, wanted) * 0.06));
      raw.push({ at: [at[0], at[1], at[2] + 45], reach: Math.min(MOST, Math.max(LEAST, spread + 210)), turn, tilt: isFight ? TILT.fight : TILT.walk });
    }
    // The first steps know no direction yet
    const known = raw.find((it) => it.turn !== 0)?.turn ?? 0.6;
    for (const it of raw) {
      if (it.turn !== 0) break;
      it.turn = known;
    }
    for (const [i, own] of raw.entries()) {
      const near = raw.slice(Math.max(0, i - SMOOTH), i + SMOOTH + 1).filter((it) => Math.hypot(it.at[0] - own.at[0], it.at[1] - own.at[1]) < 1_500);
      const mean = (of: (it: Aim) => number) => near.reduce((sum, it) => sum + of(it), 0) / near.length;
      this.steps.push({ at: [mean((it) => it.at[0]), mean((it) => it.at[1]), mean((it) => it.at[2])], reach: mean((it) => it.reach), turn: mean((it) => it.turn), tilt: mean((it) => it.tilt) });
    }
    if (this.steps.length === 0) this.steps.push({ at: [0, 0, 0], reach: MOST, turn: 0, tilt: TILT.fight });
  }

  private cut(film: Film, moments: readonly Moment[], gateAt: (plane: number, now: number) => Triple | null) {
    const isFree = (from: number) => this.cuts.every((it) => from > it.to + 6_000 || from + AWAY < it.from - 6_000);
    // Nobody wants to miss how a member dies
    const isCalm = (from: number) => !film.run.details.died.some(([t, who]) => who <= film.run.members.length && t > from - 1_000 && t < from + AWAY);
    for (const { is, t, who, plane } of moments) {
      if (is === "boss" && who !== undefined) {
        const actor = this.cast.of.get(who)!;
        const from = t + 100;
        if (!isFree(from) || !isCalm(from)) continue;
        const spot = nowhere();
        this.cuts.push({
          from,
          to: from + AWAY,
          aim: (now) => {
            const { x, y, plane: level } = actor.place(now, spot);
            const part = (now - from) / AWAY;
            // From its front, a little from the side
            const turn = -Math.PI / 2 - actor.place(from, nowhere()).heading + 0.5 + part * 0.3;
            return { at: [x, y, this.heightAt(x, y, level, now) + 125], reach: 330 - 60 * part, turn, tilt: TILT.close };
          },
        });
      } else if (is === "door" && plane !== undefined) {
        const at = gateAt(plane, t);
        const party = this.at(t).at;
        if (!at || !isFree(t) || !isCalm(t) || Math.hypot(at[0] - party[0], at[1] - party[1]) < NEAR) continue;
        const from = Math.max(0, t - 500);
        const { turn } = this.at(from);
        this.cuts.push({ from, to: from + AWAY + 300, aim: (now) => ({ at: [at[0], at[1], at[2] + 90], reach: 620 - ((now - from) / AWAY) * 90, turn: turn + ((now - from) / AWAY) * 0.2, tilt: 0.62 }) });
      }
    }
  }
}

function meanOf(points: readonly [number, number, number, number][]): Triple {
  const all = points.reduce((sum, it) => sum + it[3], 0) || 1;
  const mean = (i: 0 | 1 | 2) => points.reduce((sum, it) => sum + it[i] * it[3], 0) / all;
  return [mean(0), mean(1), mean(2)];
}

/** The shorter way from one direction to another. */
function between(from: number, to: number): number {
  const turn = (to - from) % (2 * Math.PI);
  return turn > Math.PI ? turn - 2 * Math.PI : turn < -Math.PI ? turn + 2 * Math.PI : turn;
}
