/** A picture may take so long, in milliseconds. */
const SLOW_PICTURE = 40;
const LEAST = 0.75;
/** After a break it was not slow, nobody has moved anything. */
const BREAK = 400;

/** How many points a pixel of the page has: fewer on a device that cannot keep up. */
export class Sharpness {
  now = Math.min(2, devicePixelRatio || 1);
  private before = 0;
  private slow = 0;

  /** For each picture, before it is drawn. */
  next(time = performance.now()) {
    const took = time - this.before;
    this.before = time;
    if (took > BREAK) return;
    this.slow = this.slow * 0.9 + (took > SLOW_PICTURE ? 0.1 : 0);
    if (this.slow < 0.6 || this.now <= LEAST) return;
    [this.now, this.slow] = [Math.max(LEAST, this.now * 0.75), 0];
  }
}
