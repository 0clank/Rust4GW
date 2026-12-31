// Draws a land in 3D with WebGL, for films and for maps: the land once, and everybody as the picture of the moment has them.

import type { Camera, Vector } from "../map-viewer/camera";
import type { Triple } from "./box";
import type { Gate, Land } from "./land";
import { lightOf, lookOf, SIDES, type Look } from "./looks";
import { CORNER, gateModel, modelOf } from "./models";
import type { Picture } from "./picture";
import { BOXES, FIGURES, LIGHTS, NOTHING, OF_FIGURE, OF_LIGHT, SKY, TERRAIN, wholeOf } from "./shaders";

/** Points of the picture with the shadows, to each side. */
const SHADOWS = 2_048;
/** From where the sun shines: the south-west, rather high. */
const SUN: Triple = [-0.42, -0.34, 0.8415];
const DEEP = 9_000;
/** So far under its lowest point a land ends that lies there as a whole. */
const THICK = 500;
/** The height and the thickness of a gate. */
const [GATE_HEIGHT, GATE_THICK] = [230, 34];
/** Numbers for each box: the middle, the halves, two axes and a chance. */
const OF_BOX = 13;

/** Points of the longer side of the picture with the colors of a continent. */
const TINTS = 96;
/** So far from its maps nobody knows what a continent looks like, and it is dark. */
const UNKNOWN = 24_000;

const MOST_WATCHED = 8;
/** Units around somebody that walls leave free. */
const AROUND = 150;

const FLOAT = Float32Array.BYTES_PER_ELEMENT;
const FAILED = "The 3D view could not be started.";

/** Turned so that its axes are across the light. */
const [SUN_RIGHT, SUN_UP] = ((): [Triple, Triple] => {
  const long = Math.hypot(SUN[0], SUN[1]);
  const right: Triple = [-SUN[1] / long, SUN[0] / long, 0];
  return [right, [SUN[1] * right[2] - SUN[2] * right[1], SUN[2] * right[0] - SUN[0] * right[2], SUN[0] * right[1] - SUN[1] * right[0]]];
})();

class Program {
  private readonly places = new Map<string, WebGLUniformLocation | null>();

  constructor(
    private readonly gl: WebGL2RenderingContext,
    readonly it: WebGLProgram,
  ) {}

  set(name: string, ...values: number[]) {
    const { gl } = this;
    const place = this.at(name);
    if (values.length === 1) gl.uniform1f(place, values[0]!);
    else if (values.length === 2) gl.uniform2f(place, values[0]!, values[1]!);
    else if (values.length === 3) gl.uniform3f(place, values[0]!, values[1]!, values[2]!);
    else gl.uniform4f(place, values[0]!, values[1]!, values[2]!, values[3]!);
  }

  /** Four numbers for each. */
  list(name: string, numbers: Float32Array) {
    this.gl.uniform4fv(this.at(name), numbers);
  }

  picture(name: string, place: number) {
    this.gl.uniform1i(this.at(name), place);
  }

  private at(name: string) {
    let place = this.places.get(name);
    if (place === undefined) this.places.set(name, (place = this.gl.getUniformLocation(this.it, name)));
    return place;
  }
}

/** One for the picture and one for the shadows. */
interface Pair {
  seen: Program;
  dark: Program;
}
interface Mesh {
  shape: WebGLVertexArrayObject;
  corners: number;
}
interface Crowd extends Mesh {
  each: WebGLBuffer;
}

/** What stays the same as long as the party is on a map. */
interface Scenery {
  land: Land;
  look: Look;
  walkable: WebGLTexture;
  /** The colors of the regions of a continent. */
  tints: WebGLTexture | null;
  ground: Mesh;
  /** Down from the edges of the land, or on to the horizon. */
  sides: Mesh;
  apron: Mesh;
  bridges: Mesh;
  walls: Mesh & { count: number };
}

/** A picture that lies on the ground, with north at the top. */
export interface Paint {
  area: { west: number; south: number; east: number; north: number };
  picture: HTMLCanvasElement | OffscreenCanvas | ImageBitmap;
  /** From 0 to 1. Without it, all of the picture counts. */
  strength?: number;
}

/** The middle of what is seen, and how far from it there is light. */
export interface Lit {
  at: Vector;
  reach: number;
  /** How much of what is before the middle is cut away, from 0 to 1. */
  open: number;
  /** Where nobody should be hidden behind a wall, at most `MOST_WATCHED`. */
  watched: readonly Vector[];
  /** What is around it. Without this it is the dark of a stage. A `table` is a color such as "#15121c", on which the whole land lies, and
   *  a sky says how far one can see. */
  around?: { table: string } | { sky: number };
  paint?: Paint | null;
}

export class Theatre {
  private readonly gl: WebGL2RenderingContext;
  private readonly terrain: Pair;
  private readonly boxes: Pair;
  private readonly figures: Pair;
  private readonly lights: Program;
  private readonly sky: Program;
  private readonly nothing: WebGLVertexArrayObject;
  private readonly paint: WebGLTexture;
  private painted: Paint["picture"] | null = null;
  private readonly shadows: WebGLTexture;
  private readonly darkroom: WebGLFramebuffer;
  private readonly sets = new Map<Land, Scenery>();
  private scenery: Scenery | null = null;
  private readonly crowds = new Map<string, Crowd>();
  private readonly gate: Crowd;
  private readonly sparks: Crowd;

  constructor(private readonly canvas: HTMLCanvasElement) {
    const gl = canvas.getContext("webgl2", { antialias: true, alpha: false, powerPreference: "high-performance" });
    if (!gl) throw new Error("This browser cannot draw in 3D.");
    this.gl = gl;
    const pair = ([vertex, fragment]: readonly [string, string]): Pair => ({ seen: this.program(wholeOf(vertex, false), wholeOf(fragment, false)), dark: this.program(wholeOf(vertex, true), NOTHING) });
    [this.terrain, this.boxes, this.figures] = [pair(TERRAIN), pair(BOXES), pair(FIGURES)];
    this.lights = this.program(wholeOf(LIGHTS[0], false), LIGHTS[1]);
    this.sky = this.program(SKY[0], wholeOf(SKY[1], false));
    this.nothing = gl.createVertexArray();
    this.paint = this.texture();
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
    [this.shadows, this.darkroom] = this.makeDarkroom();
    this.gate = this.crowd(gateModel());
    this.sparks = this.makeSparks();
    gl.enable(gl.DEPTH_TEST);
  }

  /** From now on this land is drawn. `doors` are its planes that can be closed. */
  enter(land: Land, look: Look, doors: ReadonlySet<number>) {
    let set = this.sets.get(land);
    if (!set) {
      const [sides, apron] = [this.makeSides(land, 0, -THICK), this.makeSides(land, 60_000, 0)];
      set = { land, look, walkable: this.pictureOfGround(land), tints: land.regions.length > 0 ? this.pictureOfRegions(land) : null, ground: this.makeGround(land), sides, apron, bridges: this.makeBridges(land, doors), walls: this.makeWalls(land) };
      this.sets.set(land, set);
    }
    this.scenery = set;
  }

  /** `width` and `height` are of the page, and `sharp` is how many points one of its pixels has. */
  draw(camera: Camera, width: number, height: number, sharp: number, lit: Lit, picture: Picture) {
    const { gl, canvas, scenery } = this;
    if (!scenery) return;
    const { land, look } = scenery;
    const { around, paint } = lit;
    const [isTable, isSky] = [around !== undefined && "table" in around, around !== undefined && "sky" in around];
    /** What else of the land is seen. On a stage nobody sees its edge. */
    const beyond = isTable ? scenery.sides : isSky ? scenery.apron : null;
    const farthest = camera.distance + (around ? Math.max(60_000, 1.6 * Math.hypot(land.east - land.west, land.north - land.south)) : 30_000);
    const [w, h] = [Math.max(1, Math.round(width * sharp)), Math.max(1, Math.round(height * sharp))];
    if (canvas.width !== w || canvas.height !== h) [canvas.width, canvas.height] = [w, h];
    for (const [shape, { numbers, count }] of picture.figures) this.fill(this.crowdOf(shape), numbers, count * OF_FIGURE);
    this.fill(this.gate, picture.gates, picture.gates.length);

    // The shadows
    const reach = lit.reach * 1.15;
    // In whole points, so that they do not shimmer while the camera moves
    const texel = (2 * reach) / SHADOWS;
    const along = (axis: Triple) => Math.round((lit.at[0] * axis[0] + lit.at[1] * axis[1] + lit.at[2] * axis[2]) / texel) * texel;
    const [right, up, far] = [along(SUN_RIGHT), along(SUN_UP), lit.at[0] * SUN[0] + lit.at[1] * SUN[1] + lit.at[2] * SUN[2]];
    const sunAt = [0, 1, 2].map((i) => SUN_RIGHT[i]! * right + SUN_UP[i]! * up + SUN[i]! * far);
    const share = (program: Program) => {
      gl.useProgram(program.it);
      program.set("sunAt", ...sunAt);
      program.set("sunRight", ...SUN_RIGHT);
      program.set("sunUp", ...SUN_UP);
      program.set("sun", ...SUN);
      program.set("sunReach", reach, around ? Math.max(DEEP, reach * 1.3) : DEEP);
    };
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.darkroom);
    gl.viewport(0, 0, SHADOWS, SHADOWS);
    gl.clear(gl.DEPTH_BUFFER_BIT);
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, null);
    gl.enable(gl.POLYGON_OFFSET_FILL);
    gl.polygonOffset(1.5, 3);
    this.drawAll((pair) => {
      share(pair.dark);
      return pair.dark;
    }, scenery, picture, null);
    gl.disable(gl.POLYGON_OFFSET_FILL);

    // The picture
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, w, h);
    const [r, g, b] = around && "table" in around ? lightOf(around.table).map((it) => it ** (1 / 2.2)) as Triple : look.fog.map((it) => tone(it)) as Triple;
    gl.clearColor(r, g, b, 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.bindTexture(gl.TEXTURE_2D, this.shadows);
    gl.activeTexture(gl.TEXTURE2);
    this.putPaint(paint?.picture ?? null);
    gl.activeTexture(gl.TEXTURE3);
    gl.bindTexture(gl.TEXTURE_2D, scenery.tints);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, scenery.walkable);
    const see = (program: Program) => {
      share(program);
      for (const name of ["eye", "right", "up", "forward"] as const) program.set(name, ...camera[name]);
      const lens = 2 * camera.focus;
      program.set("lens", lens / Math.max(1, width), lens / Math.max(1, height), Math.max(8, camera.distance / 40), farthest);
      program.set("stage", ...lit.at, lit.reach);
      program.set("air", isSky ? 2 : isTable ? 1 : 0, around && "sky" in around ? around.sky : 1);
    };
    const colors = { sunColor: look.sun, skyColor: look.sky, bounce: look.bounce, fog: look.fog, ground: look.ground, wild: look.wild, rock: look.rock, edge: look.edge, wall: look.wall, roof: look.roof, trim: look.trim };
    if (isSky) {
      see(this.sky);
      for (const name of ["sunColor", "skyColor", "bounce"] as const) this.sky.set(name, ...colors[name]);
      this.sky.set("time", picture.now / 1_000);
      gl.disable(gl.DEPTH_TEST);
      gl.bindVertexArray(this.nothing);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.enable(gl.DEPTH_TEST);
    }
    const watched = new Float32Array(MOST_WATCHED * 4);
    for (const [i, at] of lit.watched.slice(0, MOST_WATCHED).entries()) {
      const from = at.map((it, axis) => it - camera.eye[axis]!);
      const along = (axis: Vector) => from[0]! * axis[0] + from[1]! * axis[1] + from[2]! * axis[2];
      const deep = Math.max(1, along(camera.forward));
      const lens = (2 * camera.focus) / deep;
      watched.set([(along(camera.right) * lens) / Math.max(1, width), (along(camera.up) * lens) / Math.max(1, height), deep - 40, (AROUND * lens) / Math.max(1, height)], i * 4);
    }
    this.drawAll(({ seen }) => {
      see(seen);
      seen.picture("walkable", 0);
      seen.picture("shadows", 1);
      seen.picture("paint", 2);
      seen.picture("tints", 3);
      seen.set("isTinted", scenery.tints ? 1 : 0);
      for (const [name, color] of Object.entries(colors)) seen.set(name, ...color);
      seen.set("field", land.west, land.north, land.east - land.west, land.north - land.south);
      seen.set("open", lit.open);
      seen.list("watched", watched);
      seen.set("time", picture.now / 1_000);
      seen.set("strength", paint ? (paint.strength ?? 1) : 0);
      if (paint) seen.set("painted", paint.area.west, paint.area.north, paint.area.east - paint.area.west, paint.area.north - paint.area.south);
      return seen;
    }, scenery, picture, beyond, isTable);
    if (picture.lights.length === 0) return;
    this.fill(this.sparks, picture.lights, picture.lights.length);
    see(this.lights);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE);
    gl.depthMask(false);
    gl.bindVertexArray(this.sparks.shape);
    gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, picture.lights.length / OF_LIGHT);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
  }

  /** Gives back the memory of the graphics card. The canvas can not be used again. */
  close() {
    this.gl.getExtension("WEBGL_lose_context")?.loseContext();
  }

  private drawAll(use: (pair: Pair) => Program, { ground, bridges, walls }: Scenery, picture: Picture, beyond: Mesh | null, isMap = false) {
    const { gl } = this;
    const terrain = use(this.terrain);
    terrain.set("isBridge", 0);
    gl.bindVertexArray(ground.shape);
    gl.drawElements(gl.TRIANGLES, ground.corners, gl.UNSIGNED_INT, 0);
    if (beyond) {
      gl.bindVertexArray(beyond.shape);
      gl.drawArrays(gl.TRIANGLES, 0, beyond.corners);
    }
    if (bridges.corners > 0) {
      terrain.set("isBridge", 1);
      gl.bindVertexArray(bridges.shape);
      gl.drawArrays(gl.TRIANGLES, 0, bridges.corners);
    }
    if (walls.count > 0) {
      use(this.boxes);
      gl.bindVertexArray(walls.shape);
      gl.drawArraysInstanced(gl.TRIANGLES, 0, walls.corners, walls.count);
    }
    const figures = use(this.figures);
    figures.set("stretch", 1, 1, 1);
    const drawFigures = () => {
      for (const [shape, { count }] of picture.figures) {
        if (count === 0) continue;
        const crowd = this.crowdOf(shape);
        figures.set("ghostly", shape === "spirit" ? 1 : 0);
        gl.bindVertexArray(crowd.shape);
        gl.drawArraysInstanced(gl.TRIANGLES, 0, crowd.corners, count);
      }
    };
    if (isMap) {
      // On a map nobody is lost behind a wall. Those who are in sight are drawn over it
      figures.set("hidden", 1);
      gl.depthFunc(gl.GREATER);
      gl.depthMask(false);
      drawFigures();
      gl.depthFunc(gl.LESS);
      gl.depthMask(true);
    }
    figures.set("hidden", 0);
    drawFigures();
    figures.set("ghostly", 0);
    gl.bindVertexArray(this.gate.shape);
    for (let at = 0; at < picture.gates.length / OF_FIGURE; at++) {
      figures.set("stretch", picture.gateLengths[at]!, GATE_THICK, GATE_HEIGHT);
      this.from(this.gate, at);
      gl.drawArraysInstanced(gl.TRIANGLES, 0, this.gate.corners, 1);
    }
  }

  private fill(crowd: Crowd, numbers: Float32Array, count: number) {
    const { gl } = this;
    gl.bindBuffer(gl.ARRAY_BUFFER, crowd.each);
    gl.bufferData(gl.ARRAY_BUFFER, numbers.subarray(0, count), gl.DYNAMIC_DRAW);
  }

  private crowdOf(shape: string): Crowd {
    let crowd = this.crowds.get(shape);
    if (!crowd) this.crowds.set(shape, (crowd = this.crowd(modelOf(shape as Parameters<typeof modelOf>[0]))));
    return crowd;
  }

  /** The bound shape takes its numbers from the one with this place on. */
  private from(crowd: Crowd, first: number) {
    const { gl } = this;
    gl.bindBuffer(gl.ARRAY_BUFFER, crowd.each);
    for (let i = 0; i < OF_FIGURE / 4; i++) gl.vertexAttribPointer(3 + i, 4, gl.FLOAT, false, OF_FIGURE * FLOAT, (first * OF_FIGURE + i * 4) * FLOAT);
  }

  private crowd(model: Float32Array): Crowd {
    const { gl } = this;
    const shape = gl.createVertexArray();
    gl.bindVertexArray(shape);
    this.buffer(model, CORNER, [3, 3, 2]);
    const crowd = { shape, corners: model.length / CORNER, each: gl.createBuffer() };
    this.from(crowd, 0);
    for (let i = 0; i < OF_FIGURE / 4; i++) {
      gl.enableVertexAttribArray(3 + i);
      gl.vertexAttribDivisor(3 + i, 1);
    }
    return crowd;
  }

  private makeSparks(): Crowd {
    const { gl } = this;
    const shape = gl.createVertexArray();
    gl.bindVertexArray(shape);
    this.buffer(new Float32Array([-1, -1, 1, -1, 1, 1, -1, -1, 1, 1, -1, 1]), 2, [2]);
    const each = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, each);
    this.attributes(OF_LIGHT, [4, 4, 4], 1, true);
    return { shape, corners: 6, each };
  }

  /** Fills a new buffer and tells the bound shape about the numbers of each corner. */
  private buffer(numbers: Float32Array, stride: number, sizes: number[], first = 0, isEach = false) {
    const { gl } = this;
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, numbers, gl.STATIC_DRAW);
    this.attributes(stride, sizes, first, isEach);
  }

  private attributes(stride: number, sizes: number[], first: number, isEach: boolean) {
    const { gl } = this;
    let at = 0;
    for (const [i, size] of sizes.entries()) {
      gl.enableVertexAttribArray(first + i);
      gl.vertexAttribPointer(first + i, size, gl.FLOAT, false, stride * FLOAT, at * FLOAT);
      if (isEach) gl.vertexAttribDivisor(first + i, 1);
      at += size;
    }
  }

  private makeGround(land: Land): Mesh {
    const { gl } = this;
    const { columns, rows, heights, west, north, step: apart } = land;
    const numbers = new Float32Array(columns * rows * 6);
    const height = (column: number, row: number) => heights[Math.min(rows - 1, Math.max(0, row)) * columns + Math.min(columns - 1, Math.max(0, column))]!;
    for (let row = 0, at = 0; row < rows; row++) {
      for (let column = 0; column < columns; column++, at += 6) {
        const [x, y] = [height(column - 1, row) - height(column + 1, row), height(column, row + 1) - height(column, row - 1)];
        const long = Math.hypot(x, y, 2 * apart);
        numbers.set([west + column * apart, north - row * apart, height(column, row), x / long, y / long, (2 * apart) / long], at);
      }
    }
    const corners = new Uint32Array((columns - 1) * (rows - 1) * 6);
    for (let row = 0, at = 0; row < rows - 1; row++) {
      for (let column = 0; column < columns - 1; column++, at += 6) {
        const a = row * columns + column;
        corners.set([a, a + columns, a + 1, a + 1, a + columns, a + columns + 1], at);
      }
    }
    const shape = gl.createVertexArray();
    gl.bindVertexArray(shape);
    this.buffer(numbers, 6, [3, 3]);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, corners, gl.STATIC_DRAW);
    return { shape, corners: corners.length };
  }

  /** A strip around the land, from its edge `out` to the sides. It ends at the same height, or so far `down` under the lowest point. */
  private makeSides({ columns, rows, heights, west, north, step: apart }: Land, out: number, down: number): Mesh {
    const { gl } = this;
    let low = 0;
    if (down !== 0) low = heights.reduce((a, b) => Math.min(a, b), Infinity) + down;
    const numbers: number[] = [];
    const strip = (count: number, at: (step: number) => [column: number, row: number], [right, up]: [number, number]) => {
      const corner = (step: number, isOuter: boolean) => {
        const [column, row] = at(step);
        // The corners go out in both directions, so that no gap stays between two strips
        const side = out * (step === 0 ? -1 : step === count - 1 ? 1 : 0);
        const [x, y, z] = [west + column * apart, north - row * apart, heights[row * columns + column]!];
        const [east, south] = up === 0 ? [right * out, side] : [side, -up * out];
        const normal = out > 0 ? [0, 0, 1] : [right, up, 0];
        numbers.push(isOuter ? x + east : x, isOuter ? y - south : y, isOuter && down !== 0 ? low : z, ...normal);
      };
      for (let step = 0; step + 1 < count; step++) {
        for (const [one, isOuter] of [[step, false], [step, true], [step + 1, false], [step + 1, false], [step, true], [step + 1, true]] as const) corner(one, isOuter);
      }
    };
    strip(columns, (it) => [it, 0], [0, 1]);
    strip(columns, (it) => [it, rows - 1], [0, -1]);
    strip(rows, (it) => [0, it], [-1, 0]);
    strip(rows, (it) => [columns - 1, it], [1, 0]);
    const shape = gl.createVertexArray();
    gl.bindVertexArray(shape);
    this.buffer(new Float32Array(numbers), 6, [3, 3]);
    return { shape, corners: numbers.length / 6 };
  }

  private makeBridges(land: Land, doors: ReadonlySet<number>): Mesh {
    const { gl } = this;
    const places = land.bridges(doors);
    const numbers = new Float32Array(places.length * 2);
    for (let i = 0; i < places.length / 3; i++) numbers.set([places[i * 3]!, places[i * 3 + 1]!, places[i * 3 + 2]!, 0, 0, 1], i * 6);
    const shape = gl.createVertexArray();
    gl.bindVertexArray(shape);
    this.buffer(numbers, 6, [3, 3]);
    return { shape, corners: places.length / 3 };
  }

  private makeWalls(land: Land): Mesh & { count: number } {
    const { gl } = this;
    const cube: number[] = [];
    for (const axis of [0, 1, 2]) {
      for (const side of [-1, 1]) {
        const [u, v] = [(axis + 1) % 3, (axis + 2) % 3];
        for (const [p, q] of [[-1, -1], [1, -1], [1, 1], [-1, -1], [1, 1], [-1, 1]] as const) {
          const [at, looks] = [[0, 0, 0], [0, 0, 0]];
          [at[axis], at[u], at[v], looks[axis]] = [side, p, q, side];
          cube.push(...at, ...looks);
        }
      }
    }
    const numbers = new Float32Array(land.boxes.length * OF_BOX);
    // Any number for each, but always the same
    for (const [i, { at, half, axes }] of land.boxes.entries()) numbers.set([...at, ...half, ...axes[0], ...axes[1], (i * 0.618034) % 1], i * OF_BOX);
    const shape = gl.createVertexArray();
    gl.bindVertexArray(shape);
    this.buffer(new Float32Array(cube), 6, [3, 3]);
    this.buffer(numbers, OF_BOX, [3, 3, 3, 3, 1], 2, true);
    return { shape, corners: 36, count: land.boxes.length };
  }

  private pictureOfGround(land: Land): WebGLTexture {
    const { gl } = this;
    const most = gl.getParameter(gl.MAX_TEXTURE_SIZE) as number;
    const { width, height, cells } = land.walkable();
    const pen = land.within.length === 0 ? null : new OffscreenCanvas(width, height).getContext("2d");
    if (pen) {
      pen.scale(width / (land.east - land.west), -height / (land.north - land.south));
      pen.translate(-land.west, -land.north);
      for (const it of land.within) {
        const [path, [east, north]] = typeof it === "string" ? [it, [0, 0]] : [it.path, it.at];
        pen.translate(east!, north!);
        pen.fill(new Path2D(path), "evenodd");
        pen.translate(-east!, -north!);
      }
      const { data } = pen.getImageData(0, 0, width, height);
      for (let at = 0; at < cells.length; at++) cells[at] = Math.min(cells[at]!, data[at * 4 + 3]!);
    }
    if (Math.max(width, height) > most) throw new Error("This map is too large for this device.");
    const texture = this.texture();
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, width, height, 0, gl.RED, gl.UNSIGNED_BYTE, cells);
    return texture;
  }

  /** From north to south three times the whole continent: its ground, what is beside it, and where it is steep. How much one sees through it
   *  tells how far away the maps are. */
  private pictureOfRegions({ region, regions, west, east, south, north }: Land): WebGLTexture {
    const { gl } = this;
    const most = Math.max(east - west, north - south) / TINTS;
    const [width, height] = [Math.ceil((east - west) / most), Math.ceil((north - south) / most)];
    const looks = regions.map(([name]) => lookOf(name ?? region));
    const cells = new Uint8Array(width * height * 3 * 4).fill(255);
    for (let row = 0; row < height; row++) {
      for (let column = 0; column < width; column++) {
        const [x, y] = [west + (column + 0.5) * most, north - (row + 0.5) * most];
        const away = regions.map(([, left, low, right, high]) => Math.hypot(Math.max(0, left - x, x - right), Math.max(0, low - y, y - high)));
        const all = regions.map(([, left, low, right, high], at) => 1 / (0.15 + away[at]! / 20_000 + Math.hypot(x - (left + right) / 2, y - (low + high) / 2) / 200_000) ** 4);
        const known = 1 - Math.min(1, Math.min(...away) / UNKNOWN);
        const sum = all.reduce((a, b) => a + b, 0);
        for (const [band, name] of (["ground", "wild", "rock"] as const).entries()) {
          for (let i = 0; i < 3; i++) cells[((band * height + row) * width + column) * 4 + i] = 255 * (all.reduce((mixed, it, at) => mixed + it * looks[at]![name][i]!, 0) / sum) ** (1 / 2.2);
          cells[((band * height + row) * width + column) * 4 + 3] = 255 * known;
        }
      }
    }
    const texture = this.texture();
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, width, height * 3, 0, gl.RGBA, gl.UNSIGNED_BYTE, cells);
    return texture;
  }

  /** A new one, which is bound. */
  private texture(): WebGLTexture {
    const { gl } = this;
    const texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    for (const [name, value] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]] as const) {
      gl.texParameteri(gl.TEXTURE_2D, name, value);
    }
    return texture;
  }

  /** Binds the paint, and brings it to the graphics card when it is another picture than before. */
  private putPaint(picture: Paint["picture"] | null) {
    const { gl } = this;
    gl.bindTexture(gl.TEXTURE_2D, this.paint);
    if (picture === null || picture === this.painted) return;
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, picture);
    this.painted = picture;
  }

  private makeDarkroom(): [WebGLTexture, WebGLFramebuffer] {
    const { gl } = this;
    const texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.DEPTH_COMPONENT24, SHADOWS, SHADOWS);
    for (const [name, value] of [
      [gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE],
      [gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE], [gl.TEXTURE_COMPARE_FUNC, gl.LEQUAL],
    ] as const) gl.texParameteri(gl.TEXTURE_2D, name, value);
    const room = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, room);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, texture, 0);
    gl.drawBuffers([gl.NONE]);
    gl.readBuffer(gl.NONE);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    return [texture, room];
  }

  private program(vertex: string, fragment: string): Program {
    const { gl } = this;
    const program = gl.createProgram();
    for (const [kind, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]] as const) {
      const shader = gl.createShader(kind);
      if (!shader) throw new Error(FAILED);
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) console.error(gl.getShaderInfoLog(shader));
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(FAILED);
    return new Program(gl, program);
  }
}

/** As `bright` in shaders.ts does it with a color. */
const tone = (light: number) => {
  const it = light * 0.62;
  return Math.min(1, Math.max(0, (it * (2.51 * it + 0.03)) / (it * (2.43 * it + 0.59) + 0.14))) ** (1 / 2.2);
};

/** The numbers of a gate for the picture. `open` goes from 0 to 1, and then it is under the ground. */
export function putGate(numbers: number[], { at, angle }: Gate, open: number, flash: number) {
  const [x, y, z] = at;
  const [r, g, b] = lightOf("#ffcf70");
  const [mr, mg, mb] = lightOf(SIDES.people);
  numbers.push(x, y, z - open * (GATE_HEIGHT + 10) - 4, angle, mr, mg, mb, 1, r, g, b, flash, 0, 0, 0, 0, 0, 1, 0, 0);
}
