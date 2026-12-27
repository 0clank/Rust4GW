// The terrain of a map as a picture. The build editor shows it under its simulations as well.

import { STEP, type Terrain } from "./landscape";

/** Heights and their colors from the lowest to the highest, in between they mix. The map in the window of the bots has the same. */
const TINTS: [number, number, number, number][] = [
  [-3000, 22, 49, 58],
  [-200, 31, 68, 74],
  [0, 51, 80, 63],
  [1500, 77, 91, 60],
  [3500, 108, 98, 66],
  [6000, 138, 122, 92],
  [10000, 194, 182, 156],
];
/** Slopes are shaded as if they were this much steeper. */
const STEEPER = 1.8;

/** The heights as colors, lit from the north-west. */
export function mountains({ columns, rows, heights }: Terrain): OffscreenCanvas {
  const picture = new OffscreenCanvas(columns, rows);
  const pen = picture.getContext("2d");
  if (!pen) return picture;
  const image = pen.createImageData(columns, rows);
  const at = (row: number, column: number) =>
    heights[Math.min(rows - 1, Math.max(0, row)) * columns + Math.min(columns - 1, Math.max(0, column))]!;
  for (let row = 0; row < rows; row++) {
    for (let column = 0; column < columns; column++) {
      const east = ((at(row, column + 1) - at(row, column - 1)) / (2 * STEP)) * STEEPER;
      const south = ((at(row + 1, column) - at(row - 1, column)) / (2 * STEP)) * STEEPER;
      const light = (1 + 0.7 * east + 0.7 * south) / Math.hypot(1, east, south);
      const shade = Math.min(1.35, Math.max(0.45, 0.35 + 0.65 * light));
      const place = (row * columns + column) * 4;
      tint(at(row, column)).forEach((color, i) => (image.data[place + i] = color * shade));
      image.data[place + 3] = 255;
    }
  }
  pen.putImageData(image, 0, 0);
  return picture;
}

function tint(height: number): number[] {
  const above = TINTS.findIndex(([from]) => from > height);
  const [low, high] = [TINTS.at(above < 0 ? -1 : Math.max(0, above - 1))!, TINTS.at(above)!];
  const part = high[0] === low[0] ? 0 : Math.max(0, (height - low[0]) / (high[0] - low[0]));
  return [1, 2, 3].map((i) => low[i]! + (high[i]! - low[i]!) * part);
}
