// Draws the ground of a continent: pictures of the mountains and of what one can walk on, made once for each landscape.

import { isIn, type Area } from "./continent";
import { walls } from "./ground";
import { STEP, type Landscape, type Terrain } from "./landscape";
import { RIM, edgeWidth } from "./view";
import type { Point } from "./world";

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
/** The ground one can walk on is laid over the mountains, so that they shine through. */
const WALKABLE = "rgba(236, 226, 204, 0.5)";
const UPPER = "rgba(157, 184, 255, 0.55)";
const BEYOND = "rgba(236, 232, 243, 0.1)";
/** So many pixels for one unit of the game has a picture. Seen from closer, the ground is drawn anew. */
const FINE = 1 / 96;

interface Picture {
  terrain: OffscreenCanvas;
  walkable: OffscreenCanvas;
  paths: [Path2D, string][];
  edges: Path2D;
}

export class Pictures {
  private readonly made = new WeakMap<Landscape, Picture>();

  /** Draws all areas that can be seen. `pen` draws in pixels of the page, and `toScreen` finds them for a point. */
  draw(pen: CanvasRenderingContext2D, areas: Area[], zoom: number, width: number, height: number, toScreen: (at: Point) => [number, number]) {
    const seen = areas.flatMap((area) => {
      const [x, y] = toScreen({ x: area.x - area.width / 2, y: area.y + area.height / 2 });
      const [wide, high] = [area.width * zoom, area.height * zoom];
      return area.land && x < width && y < height && x + wide > 0 && y + high > 0 ? [{ x, y, wide, high, picture: this.of(area, area.land), terrain: area.land.terrain }] : [];
    });
    pen.save();
    pen.imageSmoothingQuality = "high";
    // First all mountains: where maps overlap, those of one would hide the ground of the other
    const half = (STEP * zoom) / 2;
    for (const { x, y, picture, terrain } of seen) {
      pen.drawImage(picture.terrain, x - half, y - half, terrain.columns * STEP * zoom, terrain.rows * STEP * zoom);
    }
    for (const { x, y, wide, high, picture } of seen) {
      if (zoom < FINE) {
        pen.drawImage(picture.walkable, x, y, wide, high);
        continue;
      }
      pen.save();
      pen.translate(x, y);
      pen.scale(zoom, zoom);
      paint(pen, picture, edgeWidth(zoom) / zoom);
      pen.restore();
    }
    pen.restore();
  }

  private of(area: Area, land: Landscape): Picture {
    let picture = this.made.get(land);
    if (!picture) {
      const drawn = { paths: pathsOf(area, land), edges: edgesOf(area, land) };
      const walkable = new OffscreenCanvas(Math.max(1, Math.round(area.width * FINE)), Math.max(1, Math.round(area.height * FINE)));
      const pen = walkable.getContext("2d");
      pen?.scale(FINE, FINE);
      // One pixel, so that narrow ways stay light when the picture gets small
      if (pen) paint(pen, drawn, 1 / FINE);
      picture = { terrain: mountains(land.terrain), walkable, ...drawn };
      this.made.set(land, picture);
    }
    return picture;
  }
}

function paint(pen: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D, { paths, edges }: Pick<Picture, "paths" | "edges">, edge: number) {
  for (const [path, color] of paths) {
    pen.fillStyle = color;
    pen.fill(path);
  }
  pen.lineJoin = pen.lineCap = "round";
  pen.strokeStyle = RIM;
  pen.lineWidth = edge;
  pen.stroke(edges);
}

/** Where the ground that can be reached ends. */
function edgesOf(area: Area, { west, north, pieces, links }: Landscape): Path2D {
  const path = new Path2D();
  for (const { x1, y1, x2, y2 } of walls(new Map([...pieces].filter(([place]) => !area.beyond.has(place))), links)) {
    path.moveTo(x1 - west, north - y1);
    path.lineTo(x2 - west, north - y2);
  }
  return path;
}

/** The pieces, counted from the north-west corner with y to the south. */
function pathsOf(area: Area, { west, north, pieces }: Landscape): [Path2D, string][] {
  const [ground, upper, beyond] = [new Path2D(), new Path2D(), new Path2D()];
  for (const [place, p] of pieces) {
    const path = area.beyond.has(place) ? beyond : p.plane === 0 ? ground : upper;
    path.moveTo(p.topLeft - west, north - p.top);
    path.lineTo(p.topRight - west, north - p.top);
    path.lineTo(p.bottomRight - west, north - p.bottom);
    path.lineTo(p.bottomLeft - west, north - p.bottom);
    path.closePath();
  }
  return [[beyond, BEYOND], [ground, WALKABLE], [upper, UPPER]];
}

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

/** The area at a point of the continent. Where some overlap, the one with ground there that can be reached. */
export function areaAt(areas: Area[], at: Point): Area | undefined {
  const all = areas.filter((area) => isIn(area, at));
  const stands = (area: Area) => {
    if (!area.land) return false;
    const [x, y] = [at.x - area.east, at.y - area.north];
    for (const [place, p] of area.land.pieces) {
      if (y > p.top || y < p.bottom || p.top === p.bottom || area.beyond.has(place)) continue;
      const down = (p.top - y) / (p.top - p.bottom);
      if (x >= p.topLeft + (p.bottomLeft - p.topLeft) * down && x <= p.topRight + (p.bottomRight - p.topRight) * down) return true;
    }
    return false;
  };
  const away = (area: Area) => Math.hypot(area.x - at.x, area.y - at.y);
  return all.find(stands) ?? all.sort((a, b) => away(a) - away(b))[0];
}
