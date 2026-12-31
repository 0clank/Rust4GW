import { expect, test, vi } from "vitest";
import { Flight } from "../src/flight/flight";
import { Pilot } from "../src/flight/pilot";

const flight = new Flight([[[0, 0], [10_000, 0]]], [{ is: "door", title: "Door", at: [4_000, 0] }, { is: "boss", title: "Boss", at: [8_000, 0] }], (line) => line.map(() => 0), { speed: 1_000, reach: 900, detour: 0 });

function flying() {
  const lead = vi.fn<(pilot: Pilot | null) => void>();
  const pilot = new Pilot(flight, { lead: lead as never });
  let time = 5_000;
  /** Draws so many pictures, one each 20 milliseconds. */
  const draw = (pictures: number) => {
    for (let i = 0; i < pictures; i++) pilot.at((time += 20));
  };
  return { pilot, draw, leads: () => lead.mock.lastCall?.[0] ?? null };
}

test("the visitor can take the camera at any time, and the flight goes on from where it was", () => {
  const { pilot, draw, leads } = flying();
  pilot.toggle();
  expect(leads()).toBe(pilot);
  // The first picture only says what time it is
  draw(101);
  expect(pilot.playback.now).toBe(2_000);
  pilot.taken();
  expect(pilot.playback).toMatchObject({ plays: false, now: 2_000 });
  pilot.toggle();
  // However long the visitor looked around
  pilot.at(900_000);
  expect(pilot.playback.now).toBe(2_000);
  expect(leads()).toBe(pilot);
});

test("a jump while it stands still shows the new place once, and then lets go of the camera", async () => {
  const { pilot, draw, leads } = flying();
  pilot.step(1);
  expect(leads()).toBe(pilot);
  expect(pilot.playback.now).toBe(flight.halts[0]!.from);
  draw(1);
  await Promise.resolve();
  expect(leads()).toBeNull();
  // The next jump does the same
  pilot.step(1);
  expect(leads()).toBe(pilot);
  pilot.step(1);
  expect(pilot.playback.now).toBe(flight.end);
});

test("once it has come to the end, playing begins at the start", () => {
  const { pilot, draw, leads } = flying();
  pilot.go(flight.end - 30);
  pilot.toggle();
  draw(4);
  expect(pilot.playback).toMatchObject({ plays: false, now: flight.end });
  pilot.toggle();
  expect([pilot.playback.now, leads()]).toEqual([0, pilot]);
});
