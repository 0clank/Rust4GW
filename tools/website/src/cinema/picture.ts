// What is on the stage at one time of a film: everybody, the gates and the lights, as numbers for the graphics card.
// It only goes by the time, so one can jump to any place of the film.

import { lastBefore, nowhere, type Actor, type Cast } from "./cast";
import type { Film } from "./film";
import type { Triple } from "./box";
import { stayAt, type Gate, type Stay } from "./land";
import { clothOf, lightOf, SIDES } from "./looks";
import { OF_FIGURE } from "./shaders";
import { putGate } from "./theatre";

/** For the shapes of the miniatures, whose numbers are in `figures`. */
export interface Figures {
  numbers: Float32Array;
  count: number;
}

/** Somebody who is on the stage, for the names, the bars and the camera. */
export interface Shown {
  actor: Actor;
  at: Triple;
  /** Up to its head. */
  height: number;
  health: number;
  isDead: boolean;
}

export interface Picture {
  now: number;
  figures: Map<string, Figures>;
  gates: Float32Array;
  gateLengths: number[];
  lights: Float32Array;
  shown: Shown[];
}

/** A number that goes up over somebody. */
export interface Rising {
  t: number;
  target: number;
  text: string;
  is: "hurt" | "healed" | "critical";
}

/** Times in milliseconds. */
const [FALLS, OPENS, FADES, FLASHES] = [650, 1_300, 900, 260];
/** The sizes of miniatures. People of the game are about as high as 75. */
const SIZES = { normal: 1.15, party: 1.25, boss: 1.95, minion: 0.95, spirit: 1.1 };
/** A step of the legs for so many units. */
export const STEP_LENGTH = 26;
/** Shots begin and end so high. */
const [HAND, CHEST] = [75, 70];

type Tint = Triple;
const HEALING: Tint = lightOf("#8dffb0");
const HURTING: Tint = lightOf("#ffb27a");
const STOPPED: Tint = lightOf("#ff5a8a");
const REVIVED: Tint = lightOf("#fff0b0");
const WHITE: Tint = [1, 1, 1];

export interface Skills {
  /** The profession of a skill, for its color. */
  professionOf: (skill: number) => string | null;
  /** Whether it has somebody else as its target. */
  isSpell: (skill: number) => boolean;
}

/** Everything of the film that lights up for a moment, by its time. */
interface Flash {
  t: number;
  lasts: number;
  put: (part: number, lights: number[]) => void;
}

export class Pictures {
  private readonly figures = new Map<string, Figures>();
  private readonly tints = new Map<string, Tint>();
  private readonly hits = new Map<number, [number][]>();
  private readonly doors: { stay: Stay; gate: Gate; changes: [t: number, isClosed: boolean][] }[] = [];
  readonly numbers: Rising[];
  /** The film in seconds, with the flashes that begin in each. */
  private readonly flashes: Flash[][];
  private readonly spot = nowhere();
  private readonly there = new Map<number, Triple>();

  constructor(
    private readonly film: Film,
    private readonly cast: Cast,
    private readonly stays: readonly Stay[],
    private readonly skills: Skills,
    end: number,
  ) {
    const { details } = film.run;
    const add = (map: Map<number, [number][]>, who: number, t: number) => {
      const own = map.get(who);
      if (own) own.push([t]);
      else map.set(who, [[t]]);
    };
    for (const [t, , target, , points] of details.hurt) if (points > 0) add(this.hits, target, t);
    const isWorth = (id: number) => {
      const it = cast.of.get(id);
      return it !== undefined && it.side !== "people";
    };
    this.numbers = [
      ...details.hurt.filter((it) => it[4] >= 1 && isWorth(it[2])).map(([t, , target, , points, , critical]): Rising => ({ t, target, text: String(Math.round(points)), is: critical ? "critical" : "hurt" })),
      ...details.healed.filter((it) => it[5] >= 8 && isWorth(it[2])).map(([t, , target, , , useful]): Rising => ({ t, target, text: `+${Math.round(useful)}`, is: "healed" })),
    ].sort((a, b) => a.t - b.t);
    for (const stay of stays) {
      const own = film.film.doors.filter(([t]) => stayAt(stays, t) === stay);
      for (const plane of new Set(own.map((it) => it[1]))) {
        const gate = stay.land.gate(plane);
        if (gate) this.doors.push({ stay, gate, changes: own.filter((it) => it[1] === plane).map(([t, , isClosed]) => [t, isClosed]) });
      }
    }
    this.flashes = Array.from({ length: Math.ceil(end / 1_000) + 2 }, () => []);
    this.addFlashes();
  }

  /** Before anything is asked about another time. */
  forget() {
    this.there.clear();
  }

  /** The place of somebody, also of those who are not on the stage. */
  placeOf(actor: Actor, now: number): Triple {
    const known = this.there.get(actor.id);
    if (known) return known;
    const { x, y, plane } = actor.place(now, this.spot);
    const at: Triple = [x, y, this.heightAt(x, y, plane, now)];
    this.there.set(actor.id, at);
    return at;
  }

  gateAt(plane: number, now: number): Gate | null {
    const stay = stayAt(this.stays, now);
    return this.doors.find((it) => it.stay === stay && it.gate.plane === plane)?.gate ?? null;
  }

  private heightAt = (x: number, y: number, plane: number, now: number) => stayAt(this.stays, now).land.heightAt(x, y, plane);

  at(now: number, middle: readonly [number, number, number], reach: number): Picture {
    for (const it of this.figures.values()) it.count = 0;
    const shown: Shown[] = [];
    const lights: number[] = [];
    for (const actor of this.cast.everybody) {
      if (!actor.isThere(now)) continue;
      const { spot } = this;
      actor.place(now, spot);
      if (Math.hypot(spot.x - middle[0], spot.y - middle[1]) > reach * 1.5) continue;
      shown.push(this.show(actor, now, lights));
    }
    for (let second = Math.max(0, Math.floor(now / 1_000) - 3); second <= Math.floor(now / 1_000); second++) {
      for (const { t, lasts, put } of this.flashes[second] ?? []) if (now >= t && now < t + lasts) put((now - t) / lasts, lights);
    }
    const [gates, gateLengths]: [number[], number[]] = [[], []];
    const here = stayAt(this.stays, now);
    for (const { stay, gate, changes } of this.doors) {
      if (stay !== here) continue;
      const at = lastBefore(changes, now);
      const [t, isClosed] = changes[Math.max(0, at)]!;
      const part = at <= 0 ? 1 : Math.min(1, (now - t) / OPENS);
      const eased = part * part * (3 - 2 * part);
      const open = at < 0 ? 0 : isClosed ? 1 - eased : eased;
      if (open >= 1) continue;
      gateLengths.push(gate.length);
      putGate(gates, gate, open, part < 1 ? 0.35 * (1 - part) : 0);
    }
    return { now, figures: this.figures, gates: new Float32Array(gates), gateLengths, lights: new Float32Array(lights), shown };
  }

  /** `this.spot` is where it is. */
  private show(actor: Actor, now: number, lights: number[]): Shown {
    const { spot } = this;
    const { shape, side, isBoss } = actor;
    const at: Triple = [spot.x, spot.y, this.heightAt(spot.x, spot.y, spot.plane, now)];
    this.there.set(actor.id, at);
    const died = actor.diedAt(now);
    const isDown = died === null && actor.isDown(now);
    let { heading } = spot;
    // Whoever fights looks at its target
    const target = died === null && spot.speed < 120 ? this.cast.of.get(actor.targetAt(now) ?? -1) : undefined;
    if (target) {
      const { x, y } = spot;
      const other = target.place(now, nowhere());
      if (Math.hypot(other.x - x, other.y - y) > 5) heading = Math.atan2(other.y - y, other.x - x);
    }
    const size = isBoss ? SIZES.boss : side === "party" ? SIZES.party : shape === "minion" ? SIZES.minion : shape === "spirit" ? SIZES.spirit : SIZES.normal;
    const casting = died === null ? actor.castingAt(now) : null;
    const fell = died !== null ? Math.min(1, (now - died) / FALLS) : isDown ? 0.55 : 0;
    // It falls faster and faster, and springs back a little
    const fall = fell >= 1 || isDown ? fell : fell < 0.75 ? (fell / 0.75) ** 2 : 1 - Math.sin(((fell - 0.75) / 0.25) * Math.PI) * 0.08;
    const seen = Math.min(1, (now - actor.from) / FADES + (actor.from === 0 ? 1 : 0), Number.isFinite(actor.gone) ? (actor.gone - now) / FADES : 1);
    const hit = this.lately(this.hits.get(actor.id), now, FLASHES);
    const cloth = this.tint(side === "people" ? "#8f8478" : clothOf(shape === "spirit" || shape === "minion" ? this.maker(actor) : shape));
    const base = this.tint(SIDES[side]);
    const part = this.of(shape);
    const numbers = part.numbers;
    const o = part.count++ * OF_FIGURE;
    numbers.set([...at, heading, ...cloth, size, ...base, hit * (isBoss ? 0.28 : 0.5)], o);
    // The way that it walked gives the step, so that no foot slides
    numbers.set([(spot.walked / STEP_LENGTH) % (2 * Math.PI), Math.min(1, spot.speed / 160), actor.strikeAt(now) ?? 0, casting ? Math.min(1, (now - casting.from) / 180) : 0], o + 12);
    numbers.set([fall, Math.max(0, seen) * (shape === "spirit" ? 0.8 : 1), isBoss ? 1 : 0, (actor.id * 0.618) % 1], o + 16);

    if (casting && casting.to - casting.from > 200) {
      const tint = this.tint(clothOf(this.skills.professionOf(casting.skill)));
      const done = Math.min(1, (now - casting.from) / (casting.to - casting.from));
      ring(lights, at, 62 * size, tint, 0.9, done);
      for (let i = 0; i < 5; i++) {
        const turn = now / 260 + (i / 5) * 2 * Math.PI;
        const up = (now / 900 + i / 5) % 1;
        dot(lights, [at[0] + Math.cos(turn) * (40 - 22 * up) * size, at[1] + Math.sin(turn) * (40 - 22 * up) * size, at[2] + (20 + up * 95) * size], 9, tint, 0.9 * (1 - up * 0.6));
      }
    }
    if (isBoss && died === null) {
      const tint = this.tint(clothOf(shape));
      ring(lights, at, (62 + 5 * Math.sin(now / 420)) * size, tint, 0.5, 1);
      lights.push(...at, 34 * size, 0, 0, 260 * size, 3, ...tint, 0.22);
    }
    return { actor, at, height: (shape === "minion" ? 85 : 118) * size, health: actor.healthAt(now), isDead: died !== null };
  }

  private maker(actor: Actor): string {
    const by = actor.who.by === null ? undefined : this.cast.of.get(actor.who.by);
    return (actor.who.skill ? this.skills.professionOf(actor.who.skill) : null) ?? (by ? by.shape : "ritualist");
  }

  private of(shape: string): Figures {
    let own = this.figures.get(shape);
    if (!own) this.figures.set(shape, (own = { numbers: new Float32Array(this.cast.everybody.length * OF_FIGURE), count: 0 }));
    return own;
  }

  private tint(color: string): Tint {
    let tint = this.tints.get(color);
    if (!tint) this.tints.set(color, (tint = lightOf(color)));
    return tint;
  }

  /** 1 when it was right now, and nothing after `lasts`. */
  private lately(list: [number][] | undefined, now: number, lasts: number): number {
    const last = list?.[lastBefore(list, now)];
    return last && now - last[0] < lasts ? 1 - (now - last[0]) / lasts : 0;
  }

  private flash(t: number, lasts: number, put: Flash["put"]) {
    this.flashes[Math.floor(Math.max(0, t) / 1_000)]?.push({ t, lasts, put });
  }

  private addFlashes() {
    const { film, cast, skills } = this;
    const of = (id: number) => cast.of.get(id);
    const over = (id: number, t: number, height: number): Triple | null => {
      const actor = of(id);
      if (!actor) return null;
      const { x, y, plane } = actor.place(t, nowhere());
      return [x, y, this.heightAt(x, y, plane, t) + height];
    };
    const { details } = film.run;
    for (const [, to, by, target, skill, , end] of details.used) {
      const tint = this.tint(clothOf(skills.professionOf(skill)));
      if (end === "interrupted" || end === "knocked_down") {
        this.flash(to, 500, (part, lights) => {
          const at = over(by, to, 95);
          if (at) burst(lights, at, part, STOPPED, 60, by + to);
        });
      }
      if (end !== "done") continue;
      if (target !== by && target !== 0 && skills.isSpell(skill)) {
        // From the caster to its target
        this.flash(to, 420, (part, lights) => {
          const [from, there] = [over(by, to, HAND + 20), over(target, to, CHEST)];
          if (!from || !there) return;
          const head = Math.min(1, part * 2.2);
          const tail = Math.max(0, part * 2.2 - 0.6);
          if (tail < 1) lights.push(...mix(from, there, tail, 0), 7, ...mix(from, there, head, 0), 2, ...tint, 1.2 * (1 - part));
          dot(lights, mix(from, there, head, 0), 26, tint, 1 - part);
        });
        this.flash(to + 180, 520, (part, lights) => {
          const there = over(target, to + 180, 4);
          if (there) ring(lights, there, 25 + 75 * Math.sqrt(part), tint, 0.9 * (1 - part), 1);
        });
      } else {
        this.flash(to, 700, (part, lights) => {
          const there = over(by, to, 4);
          if (there) ring(lights, there, 30 + 110 * Math.sqrt(part), tint, 0.8 * (1 - part), 1);
        });
      }
    }
    for (const [t, by, target, x, y, flies] of film.film.shots) {
      const isAlly = of(by)?.side !== "foe";
      const tint = isAlly ? this.tint("#ffe9b0") : HURTING;
      this.flash(t, Math.max(60, flies), (part, lights) => {
        const from = over(by, t, HAND);
        const there = over(target, t, CHEST);
        if (!from || !there) return;
        // To where it was aimed, not to where the target goes
        const aim: Triple = [x, y, there[2]];
        const high = Math.min(160, Math.hypot(aim[0] - from[0], aim[1] - from[1]) * 0.1);
        const head = mix(from, aim, part, high);
        lights.push(...mix(from, aim, Math.max(0, part - 0.14), high), 4.5, ...head, 2, ...tint, 0.9);
        dot(lights, head, 10, tint, 0.9);
      });
    }
    for (const [t, , target, , points, , critical] of details.hurt) {
      if (points < 25 && !critical) continue;
      this.flash(t, 380, (part, lights) => {
        const at = over(target, t, CHEST + 10);
        if (at) burst(lights, at, part, critical ? WHITE : HURTING, critical ? 70 : 34 + Math.min(40, points / 4), target + t);
      });
    }
    for (const [t, , target, , , useful] of details.healed) {
      if (useful < 15) continue;
      this.flash(t, 750, (part, lights) => {
        const at = over(target, t, 0);
        if (!at) return;
        lights.push(...at, 30, 0, 0, 170, 3, ...HEALING, 0.55 * (1 - part));
        for (let i = 0; i < 4; i++) {
          const turn = i * 1.7 + target;
          dot(lights, [at[0] + Math.cos(turn) * 28, at[1] + Math.sin(turn) * 28, at[2] + 20 + part * 120 + i * 9], 9, HEALING, 1 - part);
        }
      });
    }
    for (const [t, who] of details.died) {
      const actor = of(who);
      if (!actor) continue;
      const [tint, size] = [this.tint(SIDES[actor.side]), actor.isBoss ? 3 : 1];
      this.flash(t, actor.isBoss ? 1_600 : 700, (part, lights) => {
        const at = over(who, t, 10);
        if (!at) return;
        ring(lights, at, (30 + 120 * Math.sqrt(part)) * size, tint, 0.9 * (1 - part), 1);
        if (actor.isBoss) burst(lights, [at[0], at[1], at[2] + 110], part, tint, 230, who);
      });
    }
    for (const [t, who] of details.revived) {
      this.flash(t, 1_400, (part, lights) => {
        const at = over(who, t, 0);
        if (!at) return;
        lights.push(...at, 60 * (1 - part * 0.6), 0, 0, 700, 3, ...REVIVED, 1.1 * (1 - part));
        ring(lights, at, 40 + 80 * part, REVIVED, 1 - part, 1);
      });
    }
  }
}

function mix(a: Triple, b: Triple, part: number, high: number): Triple {
  return [a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part, a[2] + (b[2] - a[2]) * part + 4 * high * part * (1 - part)];
}
export const dot = (lights: number[], at: Triple, size: number, tint: Tint, strong: number) => void lights.push(...at, size, 0, 0, 0, 0, ...tint, strong);
/** `full` goes from 0 to 1. */
export const ring = (lights: number[], at: Triple, size: number, tint: Tint, strong: number, full: number) => void lights.push(...at, size, full, 0, 0, 1, ...tint, strong);
function burst(lights: number[], at: Triple, part: number, tint: Tint, size: number, chance: number) {
  dot(lights, at, size * (0.5 + part * 0.5), tint, 0.9 * (1 - part) ** 2);
  for (let i = 0; i < 6; i++) {
    const [turn, up] = [i * 2.4 + chance, (((i * 0.618 + chance * 0.37) % 1) - 0.3) * 1.2];
    const far = size * Math.sqrt(part);
    dot(lights, [at[0] + Math.cos(turn) * far, at[1] + Math.sin(turn) * far, at[2] + up * far], size * 0.13, tint, 1 - part);
  }
}

