import { expect, test } from "vitest";
import { foeLayerOf, isMission } from "./missions";

test("foes of a mission have switches of their own in each mode", () => {
  expect(foeLayerOf({ hard: true, mission: null })).toBe("foesHard");
  expect(foeLayerOf({ hard: false, mission: null })).toBe("foesNormal");
  expect(foeLayerOf({ hard: true, mission: "Zen Daijun" })).toBe("missionHard");
  expect(foeLayerOf({ hard: false, mission: "Zen Daijun" })).toBe("missionNormal");
});

test("a mission has the number of its outpost, or one of its own", () => {
  expect(isMission("mission")).toBe(true);
  expect(isMission("mission outpost")).toBe(true);
  expect(isMission("outpost")).toBe(false);
  expect(isMission("area")).toBe(false);
  expect(isMission(null)).toBe(false);
});
