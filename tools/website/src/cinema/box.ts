// What stands on a map, as boxes: walls, rocks, houses, and the steps of stairs.

/** A wall, a rock or the like. The axes go along its length, its width and its height, and are 1 long. */
export interface Box {
  at: Triple;
  /** Half of its size along each axis. */
  half: Triple;
  axes: [Triple, Triple, Triple];
  /** It is not farther to the east and to the north than this. */
  reach: [number, number];
  /** Whether it is wide along both of the sides that lie flat. Others are walls, posts and the like. */
  isPlatform: boolean;
}
export type Triple = [number, number, number];

/** So wide a platform is at least. */
const WIDE = 200;

/** First rolled, then pitched, then yawed: world/props.db */
export function boxOf([x, y, z, length, width, height, yaw, pitch, roll]: readonly number[]): Box {
  const of = (degrees: number) => [Math.sin((degrees * Math.PI) / 180), Math.cos((degrees * Math.PI) / 180)] as const;
  const [[sy, cy], [sp, cp], [sr, cr]] = [of(yaw!), of(pitch!), of(roll!)];
  const half: Triple = [length! / 2, width! / 2, height! / 2];
  const axes: Box["axes"] = [
    [cy * cp, sy * cp, -sp],
    [cy * sp * sr - sy * cr, sy * sp * sr + cy * cr, cp * sr],
    [cy * sp * cr + sy * sr, sy * sp * cr - cy * sr, cp * cr],
  ];
  const reach = (i: 0 | 1) => axes.reduce((sum, axis, at) => sum + Math.abs(axis[i]) * half[at]!, 0);
  const up = axes.reduce((best, axis, at) => (Math.abs(axis[2]) > Math.abs(axes[best]![2]) ? at : best), 0);
  return { at: [x!, y!, z!], half, axes, reach: [reach(0), reach(1)], isPlatform: half.every((it, at) => at === up || it * 2 >= WIDE) };
}

/** How high the lower and the upper side of a box are at a point, or nothing if it is not there. */
export function spanOf({ at, half, axes, reach }: Box, x: number, y: number): [low: number, high: number] | null {
  const [east, north] = [x - at[0], y - at[1]];
  if (Math.abs(east) > reach[0] || Math.abs(north) > reach[1]) return null;
  let [low, high] = [-Infinity, Infinity];
  for (let i = 0; i < 3; i++) {
    const axis = axes[i]!;
    const beside = east * axis[0] + north * axis[1];
    const az = axis[2];
    if (Math.abs(az) < 1e-6) {
      if (Math.abs(beside) > half[i]!) return null;
      continue;
    }
    const [one, other] = [(-half[i]! - beside) / az, (half[i]! - beside) / az];
    low = Math.max(low, Math.min(one, other));
    high = Math.min(high, Math.max(one, other));
  }
  return low < high ? [at[2] + low, at[2] + high] : null;
}

export const topOf = (box: Box, x: number, y: number): number | null => spanOf(box, x, y)?.[1] ?? null;

/** Where a line goes into a box, in parts of `way`. It is 0 if it begins in there, and nothing if it does not meet it. */
export function meets({ at, half, axes }: Box, from: Triple, way: Triple): number | null {
  let [low, high] = [0, 1];
  for (const [i, axis] of axes.entries()) {
    const beside = (from[0] - at[0]) * axis[0] + (from[1] - at[1]) * axis[1] + (from[2] - at[2]) * axis[2];
    const along = way[0] * axis[0] + way[1] * axis[1] + way[2] * axis[2];
    if (Math.abs(along) < 1e-9) {
      if (Math.abs(beside) > half[i]!) return null;
      continue;
    }
    const [one, other] = [(-half[i]! - beside) / along, (half[i]! - beside) / along];
    [low, high] = [Math.max(low, Math.min(one, other)), Math.min(high, Math.max(one, other))];
  }
  return low <= high ? low : null;
}
