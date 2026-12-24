// Draws the ground with its heights, with WebGL.

import type { Camera } from "./camera";
import { CORNER, type Relief } from "./relief";

const PLACE = `
uniform vec3 eye, right, up, forward;
uniform vec4 lens; // width and height for a depth of 1, the nearest depth and the farthest
vec4 place(vec3 at, float nearer) {
  vec3 from = at - eye;
  float deep = dot(from, forward);
  float z = (deep * (lens.w + lens.z) - 2.0 * lens.w * lens.z) / (lens.w - lens.z);
  return vec4(dot(from, right) * lens.x, dot(from, up) * lens.y, z - nearer * deep, deep);
}`;

const GROUND = [
  `#version 300 es
  ${PLACE}
  layout(location = 0) in vec3 at;
  layout(location = 1) in vec2 look;
  out vec2 seen;
  void main() { gl_Position = place(at, 0.0); seen = look; }`,
  `#version 300 es
  precision mediump float;
  uniform vec3 ground, upper, beyond, edge;
  in vec2 seen;
  out vec4 color;
  void main() {
    vec3 own = seen.y < 0.5 ? ground : seen.y < 1.5 ? upper : seen.y < 2.5 ? beyond : edge;
    color = vec4(min(vec3(1.0), own * seen.x), 1.0);
  }`,
];

const EDGES = [
  `#version 300 es
  ${PLACE}
  layout(location = 0) in vec3 at;
  void main() { gl_Position = place(at, 0.0004); }`,
  `#version 300 es
  precision mediump float;
  uniform vec3 edge;
  out vec4 color;
  void main() { color = vec4(edge, 1.0); }`,
];

const parts = (color: string): [number, number, number] => {
  const all = Number.parseInt(color.slice(1), 16);
  return [(all >> 16) / 255, ((all >> 8) & 255) / 255, (all & 255) / 255];
};

export class Scene {
  private readonly gl: WebGL2RenderingContext;
  private readonly ground: WebGLProgram;
  private readonly edges: WebGLProgram;
  private readonly groundShape: WebGLVertexArrayObject;
  private readonly edgeShape: WebGLVertexArrayObject;
  private readonly buffers: [WebGLBuffer, WebGLBuffer];
  private relief: Relief | undefined;

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly colors: { solid: string; ground: string; upper: string; beyond: string; edge: string },
  ) {
    const gl = canvas.getContext("webgl2", { antialias: true });
    if (!gl) throw new Error("This browser cannot draw in 3D.");
    this.gl = gl;
    this.ground = this.program(GROUND);
    this.edges = this.program(EDGES);
    this.buffers = [gl.createBuffer(), gl.createBuffer()];
    const size = Float32Array.BYTES_PER_ELEMENT;
    this.groundShape = gl.createVertexArray();
    gl.bindVertexArray(this.groundShape);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffers[0]);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, CORNER * size, 0);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 2, gl.FLOAT, false, CORNER * size, 3 * size);
    this.edgeShape = gl.createVertexArray();
    gl.bindVertexArray(this.edgeShape);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffers[1]);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);
    gl.enable(gl.DEPTH_TEST);
  }

  show(relief: Relief) {
    const { gl } = this;
    for (const [buffer, data] of [[this.buffers[0], relief.triangles], [this.buffers[1], relief.edges]] as const) {
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
    }
    this.relief = relief;
  }

  /** `all` also draws the ground that cannot be reached. */
  draw(camera: Camera, width: number, height: number, all: boolean) {
    const { gl, canvas, relief } = this;
    if (!relief) return;
    const numbers = all ? { triangles: relief.triangles.length, edges: relief.edges.length } : relief.reachable;
    const [w, h] = [Math.round(width * devicePixelRatio), Math.round(height * devicePixelRatio)];
    if (canvas.width !== w || canvas.height !== h) [canvas.width, canvas.height] = [w, h];
    gl.viewport(0, 0, w, h);
    gl.clearColor(...parts(this.colors.solid), 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    for (const [program, shape, kind, count] of [
      [this.ground, this.groundShape, gl.TRIANGLES, numbers.triangles / CORNER],
      [this.edges, this.edgeShape, gl.LINES, numbers.edges / 3],
    ] as const) {
      gl.useProgram(program);
      const at = (name: string) => gl.getUniformLocation(program, name);
      for (const name of ["eye", "right", "up", "forward"] as const) gl.uniform3f(at(name), ...camera[name]);
      const lens = 2 * camera.focus;
      gl.uniform4f(at("lens"), lens / Math.max(1, width), lens / Math.max(1, height), camera.distance / 20, camera.distance * 20 + 50_000);
      for (const name of ["ground", "upper", "beyond", "edge"] as const) gl.uniform3f(at(name), ...parts(this.colors[name]));
      gl.bindVertexArray(shape);
      gl.drawArrays(kind, 0, count);
    }
  }

  private program(sources: string[]): WebGLProgram {
    const { gl } = this;
    const program = gl.createProgram();
    for (const [i, source] of sources.entries()) {
      const shader = gl.createShader(i === 0 ? gl.VERTEX_SHADER : gl.FRAGMENT_SHADER);
      if (!shader) throw new Error("The 3D view could not be started.");
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error("The 3D view could not be started.");
    return program;
  }
}
