// The miniatures of a film, made of simple bodies: no picture and no model is from the game. They look to the east and are about 100 high.

import type { Shape } from "./cast";
import type { Triple } from "./land";

/** Numbers for each corner: the place, the direction that it looks to, its paint and the part it moves with. */
export const CORNER = 8;

/** Cloth and side get their color from whom the miniature shows. */
export const enum Paint { Cloth, Skin, Metal, Leather, Side, Glow, Wood, Pale, Dark }
/** What moves by itself. The theatre knows how: `turned` in theatre.ts */
export const enum Part { Body, Right, Left, LegRight, LegLeft, Base }

const ROUND = 12;

export class Model {
  readonly corners: number[] = [];

  triangle(a: Triple, b: Triple, c: Triple, paint: Paint, part: Part) {
    const [u, v] = [b.map((it, i) => it - a[i]!), c.map((it, i) => it - a[i]!)] as [number[], number[]];
    const n = [u[1]! * v[2]! - u[2]! * v[1]!, u[2]! * v[0]! - u[0]! * v[2]!, u[0]! * v[1]! - u[1]! * v[0]!];
    const long = Math.hypot(...n);
    if (long < 1e-6) return;
    for (const at of [a, b, c]) this.corners.push(...at, n[0]! / long, n[1]! / long, n[2]! / long, paint, part);
  }

  /** Round about a line upwards. `rings` are the radius and the height, from below. `wide` makes it wider than deep. */
  turned(rings: [radius: number, height: number][], paint: Paint, { at = [0, 0], part = Part.Body, wide = 1, round = ROUND }: Turned = {}) {
    const point = ([radius, z]: [number, number], step: number): Triple => {
      const angle = (step / round) * 2 * Math.PI;
      return [at[0] + Math.cos(angle) * radius, at[1] + Math.sin(angle) * radius * wide, z];
    };
    for (let i = 0; i + 1 < rings.length; i++) {
      const [low, high] = [rings[i]!, rings[i + 1]!];
      for (let step = 0; step < round; step++) {
        const [a, b, c, d] = [point(low, step), point(low, step + 1), point(high, step), point(high, step + 1)];
        this.triangle(a, b, d, paint, part);
        this.triangle(a, d, c, paint, part);
      }
    }
    return this;
  }

  /** A block between two points, `width` to the sides and `thick` the other way. It can end in another size. */
  bar(from: Triple, to: Triple, width: number, thick: number, paint: Paint, part = Part.Body, end = 1) {
    const along = to.map((it, i) => it - from[i]!) as Triple;
    const long = Math.hypot(...along);
    const f = along.map((it) => it / long) as Triple;
    // Sideways as far as possible
    const side: Triple = Math.abs(f[1]) > 0.9 ? [1, 0, 0] : normal([0, 1, 0], f);
    const other: Triple = [f[1] * side[2] - f[2] * side[1], f[2] * side[0] - f[0] * side[2], f[0] * side[1] - f[1] * side[0]];
    const corner = (at: Triple, s: number, o: number, size: number): Triple =>
      [0, 1, 2].map((i) => at[i]! + (side[i]! * s * width * size) / 2 + (other[i]! * o * thick * size) / 2) as Triple;
    const [a, b] = [
      ([[-1, -1], [1, -1], [1, 1], [-1, 1]] as const).map(([s, o]) => corner(from, s, o, 1)),
      ([[-1, -1], [1, -1], [1, 1], [-1, 1]] as const).map(([s, o]) => corner(to, s, o, end)),
    ];
    const four = (p: Triple, q: Triple, r: Triple, t: Triple) => {
      this.triangle(p, q, r, paint, part);
      this.triangle(p, r, t, paint, part);
    };
    for (let i = 0; i < 4; i++) four(a[i]!, a[(i + 1) % 4]!, b[(i + 1) % 4]!, b[i]!);
    four(a[3]!, a[2]!, a[1]!, a[0]!);
    four(b[0]!, b[1]!, b[2]!, b[3]!);
    return this;
  }
}
interface Turned {
  at?: [number, number];
  part?: Part;
  wide?: number;
  round?: number;
}

/** `v` without what goes along `f`, 1 long. */
function normal(v: Triple, f: Triple): Triple {
  const along = v[0] * f[0] + v[1] * f[1] + v[2] * f[2];
  const rest = v.map((it, i) => it - along * f[i]!) as Triple;
  const long = Math.hypot(...rest);
  return rest.map((it) => it / long) as Triple;
}

/** The arms turn about these heights: theatre.ts has the same numbers. */
export const [SHOULDER, HIP, ARM_OUT] = [72, 38, 15] as const;
const R = Part.Right;
const L = Part.Left;
/** Where the hands are. */
const [RIGHT, LEFT]: [Triple, Triple] = [[14, -ARM_OUT - 3, 48], [14, ARM_OUT + 3, 48]];

const stand = (model: Model) =>
  model.turned([[0.1, 0], [32, 0], [32, 3], [29, 7], [0.1, 7]], Paint.Side, { part: Part.Base, round: 24 }).turned([[26, 7.3], [0.1, 7.3]], Paint.Dark, { part: Part.Base, round: 24 });

const head = (model: Model, paint = Paint.Skin) => model.turned([[0.1, 79], [6, 81], [8.5, 87], [8, 93], [5, 97.5], [0.1, 98.5]], paint, { wide: 0.9 });
const hair = (model: Model, paint = Paint.Dark) => model.turned([[8, 86], [9.4, 91], [8.4, 96], [4, 100], [0.1, 100.5]], paint, { at: [-1.5, 0], wide: 0.95 });

/** Legs that walk, for those in armor. */
const legs = (model: Model, paint = Paint.Leather) =>
  model
    .bar([0, -6.5, 42], [0, -6.5, 8], 9, 11, paint, Part.LegRight, 0.75)
    .bar([0, 6.5, 42], [0, 6.5, 8], 9, 11, paint, Part.LegLeft, 0.75)
    .bar([-2, -6.5, 10], [10, -6.5, 9], 9, 6, Paint.Dark, Part.LegRight)
    .bar([-2, 6.5, 10], [10, 6.5, 9], 9, 6, Paint.Dark, Part.LegLeft);

const arms = (model: Model, paint = Paint.Cloth, hands = Paint.Skin) =>
  model
    .bar([0, -ARM_OUT, SHOULDER], RIGHT, 7, 7, paint, R, 0.8)
    .bar([0, ARM_OUT, SHOULDER], LEFT, 7, 7, paint, L, 0.8)
    .bar([12, -ARM_OUT - 3, 50], [18, -ARM_OUT - 3, 46], 6, 6, hands, R)
    .bar([12, ARM_OUT + 3, 50], [18, ARM_OUT + 3, 46], 6, 6, hands, L);

const torso = (model: Model, paint = Paint.Cloth) => model.turned([[10, 38], [9.5, 48], [12, 62], [13, 70], [9, 77], [3.5, 80]], paint, { wide: 1.25 }).turned([[10.6, 44], [10.6, 48]], Paint.Leather, { wide: 1.25 });
const skirt = (model: Model, long = 14) => model.turned([[13, long], [10, 46]], Paint.Cloth, { wide: 1.15 });
const robe = (model: Model) => model.turned([[21, 8], [19, 12], [12, 36], [10, 47]], Paint.Cloth, { wide: 1.05 }).turned([[21.6, 8], [21, 12]], Paint.Pale, { wide: 1.05 });

const shoulders = (model: Model, paint = Paint.Metal) => {
  for (const side of [-1, 1]) model.turned([[8, 68], [8.5, 72], [6, 77], [0.1, 79]], paint, { at: [0, side * (ARM_OUT + 1)], round: 8 });
  return model;
};

const shield = (model: Model) => model.bar([19, LEFT[1] + 2, 72], [19, LEFT[1] + 2, 34], 24, 4, Paint.Metal, L, 0.55).bar([21.5, LEFT[1] + 2, 65], [21.5, LEFT[1] + 2, 44], 11, 3, Paint.Cloth, L, 0.6);
const staff = (model: Model, paint = Paint.Wood) => model.bar([16, RIGHT[1], 6], [16, RIGHT[1], 104], 3.4, 3.4, paint, R);
const orb = (model: Model, height: number, size: number, part = R, at: [number, number] = [16, RIGHT[1]]) =>
  model.turned([[0.1, height - size], [size * 0.75, height - size * 0.6], [size, height], [size * 0.75, height + size * 0.6], [0.1, height + size]], Paint.Glow, { at, part, round: 8 });

const MADE: Record<Shape, (model: Model) => void> = {
  warrior(m) {
    shoulders(arms(skirt(torso(legs(m, Paint.Metal), Paint.Metal), 28), Paint.Metal, Paint.Leather));
    // A closed helmet with a crest, a sword and a shield
    m.turned([[8, 78], [9.5, 84], [9.5, 92], [6, 98], [0.1, 100]], Paint.Metal, { wide: 0.92 }).bar([8.5, 0, 89], [10.5, 0, 89], 11, 2.5, Paint.Dark);
    m.bar([7, 0, 99], [-11, 0, 96], 3, 9, Paint.Cloth, Part.Body, 0.7);
    m.bar([13, RIGHT[1], 47], [21, RIGHT[1], 51], 13, 3, Paint.Leather, R).bar([18, RIGHT[1], 49], [52, RIGHT[1], 66], 2.5, 7, Paint.Metal, R, 0.55);
    shield(m);
  },
  ranger(m) {
    head(arms(skirt(torso(legs(m)), 30), Paint.Leather));
    m.turned([[11, 76], [11.5, 86], [9.5, 94], [5, 100], [0.1, 104]], Paint.Cloth, { at: [-3, 0] });
    // The bow is in the left hand, and the arrows are on the back
    const bow: Triple[] = [[8, LEFT[1], 14], [17, LEFT[1], 26], [21, LEFT[1], 48], [17, LEFT[1], 70], [8, LEFT[1], 82]];
    for (let i = 0; i < 4; i++) m.bar(bow[i]!, bow[i + 1]!, 3, 4.5, Paint.Wood, L);
    m.bar(bow[0]!, bow[4]!, 0.8, 0.8, Paint.Pale, L);
    m.bar([-13, 6, 50], [-15, -6, 82], 8, 8, Paint.Leather).bar([-15, -6, 82], [-16, -8, 90], 5, 5, Paint.Pale);
  },
  monk(m) {
    head(arms(torso(robe(m))));
    m.turned([[12.5, 74], [12, 77], [6, 80]], Paint.Pale, { wide: 1.2 }).bar([13, 0, 72], [20, 0, 12], 9, 1.5, Paint.Pale);
    staff(m, Paint.Pale);
    orb(m, 109, 6);
    for (let i = 0; i < 8; i++) {
      const [a, b] = [(i / 8) * 2 * Math.PI, ((i + 1) / 8) * 2 * Math.PI];
      m.bar([16, RIGHT[1] + Math.cos(a) * 11, 109 + Math.sin(a) * 11], [16, RIGHT[1] + Math.cos(b) * 11, 109 + Math.sin(b) * 11], 2, 2, Paint.Metal, R);
    }
  },
  necromancer(m) {
    head(arms(torso(robe(m), Paint.Dark)), Paint.Pale);
    shoulders(m, Paint.Pale);
    for (const side of [-1, 1]) m.bar([0, side * 16, 74], [-5, side * 25, 92], 5, 5, Paint.Pale, Part.Body, 0.1).bar([3, side * 5, 95], [-3, side * 10, 110], 4, 4, Paint.Dark, Part.Body, 0.1);
    staff(m, Paint.Dark);
    m.turned([[0.1, 101], [4.5, 103], [7, 109], [5, 114], [0.1, 115]], Paint.Pale, { at: [16, RIGHT[1]], part: R, round: 8 });
    orb(m, 109, 3, R, [21.5, RIGHT[1]]);
  },
  mesmer(m) {
    hair(head(arms(torso(robe(m)))), Paint.Cloth);
    // A high collar, a mask and a cane
    m.bar([-9, 0, 72], [-15, 0, 101], 26, 2.5, Paint.Cloth, Part.Body, 1.35).bar([7.5, 0, 89], [9.5, 0, 90], 14, 4.5, Paint.Metal);
    m.bar([16, RIGHT[1], 8], [16, RIGHT[1], 60], 2.6, 2.6, Paint.Metal, R);
    orb(m, 64, 5);
  },
  elementalist(m) {
    hair(head(arms(torso(robe(m)))), Paint.Leather);
    m.bar([-6, 0, 76], [-20, 0, 12], 24, 2.5, Paint.Cloth, Part.Body, 1.5);
    staff(m);
    orb(m, 112, 8);
    for (const side of [-1, 1]) m.bar([16, RIGHT[1], 102], [16, RIGHT[1] + side * 10, 117], 3, 3, Paint.Metal, R, 0.5);
  },
  assassin(m) {
    head(arms(torso(legs(m, Paint.Dark)), Paint.Dark));
    hair(m).bar([-8, 0, 94], [-24, 0, 84], 5, 5, Paint.Dark, Part.Body, 0.4).bar([6.5, 0, 84], [9, 0, 84], 14, 7, Paint.Cloth);
    m.bar([-9, 3, 82], [-28, 8, 62], 7, 2, Paint.Cloth, Part.Body, 0.5);
    for (const [part, y] of [[R, RIGHT[1]], [L, LEFT[1]]] as const) m.bar([16, y, 48], [40, y, 54], 2, 5.5, Paint.Metal, part, 0.3);
  },
  ritualist(m) {
    head(arms(torso(robe(m))), Paint.Skin);
    // A wide hat of straw, beads and a staff with ribbons
    m.turned([[25, 91], [13, 97], [0.1, 107]], Paint.Wood, { round: 14 }).turned([[0.1, 90.8], [25, 90.8]], Paint.Leather, { round: 14 });
    for (let i = -2; i <= 2; i++) m.turned([[0.1, 63], [2.8, 65.5], [0.1, 68]], Paint.Glow, { at: [14.5 - Math.abs(i), i * 4.5], round: 6 });
    staff(m);
    m.bar([16, RIGHT[1], 100], [8, RIGHT[1] - 3, 74], 6, 1.5, Paint.Cloth, R, 0.6);
    orb(m, 108, 5);
  },
  paragon(m) {
    head(shoulders(arms(skirt(torso(legs(m, Paint.Skin)), 26), Paint.Skin)));
    m.turned([[9, 87], [9.8, 91], [6, 97], [0.1, 99]], Paint.Metal).bar([-1, 0, 96], [-13, 0, 108], 4, 9, Paint.Cloth, Part.Body, 0.6);
    for (const side of [-1, 1]) m.bar([-8, side * 7, 72], [-22, side * 27, 100], 12, 2.5, Paint.Pale, Part.Body, 0.35).bar([-8, side * 6, 66], [-22, side * 24, 80], 9, 2.5, Paint.Pale, Part.Body, 0.35);
    m.bar([-20, RIGHT[1], 44], [44, RIGHT[1], 60], 3, 3, Paint.Wood, R).bar([44, RIGHT[1], 60], [60, RIGHT[1], 64], 7, 3, Paint.Metal, R, 0.1);
    shield(m);
  },
  dervish(m) {
    head(arms(torso(robe(m)), Paint.Cloth), Paint.Dark);
    m.turned([[12, 74], [11.5, 86], [10, 95], [5, 102], [0.1, 105]], Paint.Cloth, { at: [-2.5, 0] });
    m.bar([16, RIGHT[1], 8], [16, RIGHT[1], 108], 3.4, 3.4, Paint.Wood, R);
    m.bar([14, RIGHT[1], 107], [38, RIGHT[1], 106], 2, 10, Paint.Metal, R, 0.8).bar([38, RIGHT[1], 106], [54, RIGHT[1], 94], 2, 8, Paint.Metal, R, 0.1);
  },
  nobody(m) {
    hair(head(arms(skirt(torso(legs(m)), 26))));
  },
  spirit(m) {
    m.turned([[7, 14], [20, 24], [15, 46], [18, 66], [10, 84], [12, 94], [7, 104], [0.1, 110]], Paint.Glow, { round: 10 });
    m.turned([[0.1, 88.5], [3, 92], [0.1, 95]], Paint.Dark, { at: [10.5, -4], round: 6 }).turned([[0.1, 88.5], [3, 92], [0.1, 95]], Paint.Dark, { at: [10.5, 4], round: 6 });
    for (const side of [-1, 1]) m.bar([2, side * 16, 66], [18, side * 30, 48], 8, 4, Paint.Glow, side < 0 ? R : L, 0.2);
  },
  minion(m) {
    // Bent forward, with a spine of bones
    m.bar([-8, 0, 40], [16, 0, 58], 26, 20, Paint.Skin, Part.Body, 0.9).turned([[0.1, 50], [8, 53], [9, 60], [5, 67], [0.1, 68]], Paint.Pale, { at: [23, 0] });
    for (let i = 0; i < 4; i++) m.bar([-8 + i * 7, 0, 50 + i * 4], [-20 + i * 7, 0, 66 + i * 4], 4, 4, Paint.Pale, Part.Body, 0.1);
    m.bar([-6, -8, 42], [-2, -10, 8], 9, 9, Paint.Skin, Part.LegRight, 0.6).bar([-6, 8, 42], [-2, 10, 8], 9, 9, Paint.Skin, Part.LegLeft, 0.6);
    for (const [part, side] of [[R, -1], [L, 1]] as const) {
      m.bar([8, side * 14, 58], [26, side * 18, 30], 7, 7, Paint.Skin, part, 0.8);
      for (const out of [-3, 0, 3]) m.bar([26, side * 18 + out, 31], [38, side * 18 + out * 1.5, 24], 2.5, 2.5, Paint.Pale, part, 0.1);
    }
  },
};

/** The corners of a miniature on its stand. */
export function modelOf(shape: Shape): Float32Array {
  const model = new Model();
  MADE[shape](stand(model));
  return new Float32Array(model.corners);
}

/** A gate: 1 long from west to east, 1 thick and 1 high. */
export function gateModel(): Float32Array {
  const model = new Model();
  const block = (x1: number, x2: number, z1: number, z2: number, thick: number, paint: Paint) =>
    model.bar([(x1 + x2) / 2, 0, z1], [(x1 + x2) / 2, 0, z2], thick, x2 - x1, paint);
  const BARS = 9;
  for (let i = 0; i < BARS; i++) {
    const x = -0.46 + (0.92 * i) / (BARS - 1);
    block(x - 0.016, x + 0.016, 0, 0.94, 0.45, Paint.Metal);
  }
  for (const z of [0.16, 0.5, 0.82]) block(-0.49, 0.49, z - 0.03, z + 0.03, 0.8, Paint.Wood);
  block(-0.5, 0.5, 0.94, 1, 1, Paint.Side);
  for (const x of [-0.5, 0.48]) block(x, x + 0.02, 0, 1, 1, Paint.Side);
  return new Float32Array(model.corners);
}
