// Looks at a point of the map from above and from the side. x grows to the east, y to the north and z up.

/** The angle that the height of the window spans. */
const SPAN = (40 * Math.PI) / 180;

export type Vector = readonly [number, number, number];

const dot = (a: Vector, b: Vector) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

export class Camera {
  /** Turned to the right from the north. */
  turn = 0;
  /** From above, 90 degrees is straight down. */
  tilt = (50 * Math.PI) / 180;

  eye: Vector = [0, 0, 0];
  right: Vector = [1, 0, 0];
  up: Vector = [0, 1, 0];
  forward: Vector = [0, 0, -1];
  /** Pixels for one unit at a distance of 1. */
  focus = 1;
  distance = 1;
  private width = 1;
  private height = 1;

  rotate(turn: number, tilt: number) {
    this.turn = (this.turn + turn) % (2 * Math.PI);
    this.tilt = Math.min(1.5, Math.max(0.25, this.tilt + tilt));
  }

  /** `zoom` is how many pixels one unit has at `target`. */
  look(target: Vector, zoom: number, width: number, height: number) {
    [this.width, this.height] = [Math.max(1, width), Math.max(1, height)];
    this.focus = this.height / 2 / Math.tan(SPAN / 2);
    this.distance = this.focus / zoom;
    const [st, ct, sp, cp] = [Math.sin(this.turn), Math.cos(this.turn), Math.sin(this.tilt), Math.cos(this.tilt)];
    this.right = [ct, -st, 0];
    this.up = [st * sp, ct * sp, cp];
    this.forward = [st * cp, ct * cp, -sp];
    this.eye = [
      target[0] - this.forward[0] * this.distance,
      target[1] - this.forward[1] * this.distance,
      target[2] - this.forward[2] * this.distance,
    ];
  }

  /** Where a point is on the canvas. Undefined if it is behind the eye. */
  toScreen(at: Vector): [number, number] | undefined {
    const from: Vector = [at[0] - this.eye[0], at[1] - this.eye[1], at[2] - this.eye[2]];
    const deep = dot(from, this.forward);
    if (deep < this.distance / 100) return undefined;
    const scale = this.focus / deep;
    return [this.width / 2 + dot(from, this.right) * scale, this.height / 2 - dot(from, this.up) * scale];
  }

  /** From the eye through a point of the canvas, 1 long. */
  way(x: number, y: number): Vector {
    const [sideways, upwards] = [(x - this.width / 2) / this.focus, (this.height / 2 - y) / this.focus];
    const along = (i: 0 | 1 | 2) => this.forward[i] + this.right[i] * sideways + this.up[i] * upwards;
    const long = Math.hypot(1, sideways, upwards);
    return [along(0) / long, along(1) / long, along(2) / long];
  }

  /** The point at that height under a point of the canvas. Undefined above the horizon. */
  toMap(x: number, y: number, z: number): { x: number; y: number } | undefined {
    const [sideways, upwards] = [(x - this.width / 2) / this.focus, (this.height / 2 - y) / this.focus];
    const along = (i: 0 | 1 | 2) => this.forward[i] + this.right[i] * sideways + this.up[i] * upwards;
    const far = (z - this.eye[2]) / along(2);
    if (!(far > 0) || !Number.isFinite(far)) return undefined;
    return { x: this.eye[0] + along(0) * far, y: this.eye[1] + along(1) * far };
  }
}
