import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { Clock } from "../src/build-editor/clock";

const FRAME = 100;
/** In 100 milliseconds a replay goes on by 4 seconds. */
const STEP = 4_000;

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["performance", "setTimeout", "clearTimeout"] });
  vi.stubGlobal("requestAnimationFrame", (next: (time: number) => void) => setTimeout(() => next(performance.now()), FRAME));
  vi.stubGlobal("cancelAnimationFrame", clearTimeout);
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

test("a replay begins again after its end, and stops there", () => {
  const clock = new Clock(10_000);
  const heard: number[] = [];
  clock.hear(() => heard.push(clock.now));
  clock.toggle();
  vi.advanceTimersByTime(2 * FRAME);
  expect([clock.now, clock.plays]).toEqual([2 * STEP, true]);
  vi.advanceTimersByTime(5 * FRAME);
  expect([clock.now, clock.plays]).toEqual([10_000, false]);
  expect(heard.at(-1)).toBe(10_000);
});

test("a pause keeps the time, and choosing another one ends the replay", () => {
  const clock = new Clock(100_000, 20_000);
  clock.toggle();
  vi.advanceTimersByTime(FRAME);
  clock.toggle();
  vi.advanceTimersByTime(5 * FRAME);
  expect([clock.now, clock.plays]).toEqual([20_000 + STEP, false]);

  clock.toggle();
  clock.set(50_000);
  vi.advanceTimersByTime(5 * FRAME);
  expect([clock.now, clock.plays]).toEqual([50_000, false]);
  // Nothing is before the beginning
  clock.set(-1);
  expect(clock.now).toBe(0);
});
