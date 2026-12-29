// Which exit leads to which map. The list is that of the bots.

import list from "../../../../crates/gw-data/src/connections.txt?raw";

/** An exit of the map `from`, and where one comes out on the map `to`. */
export interface Way {
  from: number;
  to: number;
  x: number;
  y: number;
  /** Where one comes out on `to`: its exit that leads back. */
  there: [x: number, y: number];
  /** There and here are the same place, because both maps have the same ground */
  isGate: boolean;
}

/** Each line has a map and its exit, and the same for the map behind it. It counts in both directions. */
export const readWays = (text: string): Way[] =>
  text.split("\n").flatMap((line) => {
    const [from, x, y, to, thereX, thereY] = line.split(" ").map(Number);
    if (from === undefined || x === undefined || y === undefined || to === undefined || thereX === undefined || thereY === undefined) return [];
    if (![from, x, y, to, thereX, thereY].every(Number.isFinite)) return [];
    const isGate = x === thereX && y === thereY;
    return [{ from, to, x, y, there: [thereX, thereY], isGate }, { from: to, to: from, x: thereX, y: thereY, there: [x, y], isGate }];
  });

/** From each map. */
export const WAYS: ReadonlyMap<number, Way[]> = Map.groupBy(readWays(list), (way) => way.from);
