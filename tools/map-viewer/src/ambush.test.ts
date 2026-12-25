import { expect, test } from "vitest";
import { ambushOf } from "./ambush";

test("a foe that appeared is an ambush, but not one that walked there", () => {
  expect(ambushOf({ appeared: true, walking: false, wave: 0 })).toBe("ambushes");
  expect(ambushOf({ appeared: true, walking: true, wave: 0 })).toBeNull();
  expect(ambushOf({ appeared: false, walking: false, wave: 0 })).toBeNull();
});

test("a foe that waits for the death of others is no ambush", () => {
  expect(ambushOf({ appeared: true, walking: false, wave: 1 })).toBe("waves");
});
