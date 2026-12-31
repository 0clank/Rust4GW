import { gunzipSync } from "node:zlib";
import { expect, test } from "vitest";
import { findHome } from "../server/home";
import { stagesIn } from "../server/stage";
import type { Stage } from "../src/cinema/film";

const stages = stagesIn(findHome());
const open = async (name: string) => JSON.parse(gunzipSync((await stages(name))!.bytes).toString()) as Stage;

test("the land of a map has its heights, its ground and what stands on it", async () => {
  const land = await open("215");
  expect(land).toMatchObject({ map: 215, region: "Kaineng City" });
  // Whole rows, and nine numbers for each box
  expect(land.terrain.length % land.columns).toBe(0);
  expect(land.boxes.length % 9).toBe(0);
  expect(Math.min(land.pieces.length, land.links.length, land.boxes.length)).toBeGreaterThan(100);
});

test("a mission with another ground than its outpost has both", async () => {
  // Kodonur Crossroads
  const [mission, outpost] = [await open("424"), await open("outpost-424")];
  expect([mission.west, mission.north, mission.pieces.length]).not.toEqual([outpost.west, outpost.north, outpost.pieces.length]);
  expect(await stages("outpost-215")).toBeNull();
});

test("there is no land for a map that nobody knows, or for what is no map", async () => {
  for (const name of ["1", "999999", "215; drop", "-1", "", "outpost-"]) expect(await stages(name)).toBeNull();
});
