import { expect, test } from "vitest";
import { matching, type Option } from "./picker";

const option = (key: string, name: string, about = ""): Option => ({ key, name, about, group: "With ground" });
const maps = [option("265", "Nahpui Quarter", "area, 111 foes"), option("216", "Nahpui Quarter", "mission"), option("266", "Urgoz's Warren"), option("30", "The Quarter")];
const keys = (typed: string) => matching(maps, typed).map(({ key }) => key);

test("finds a map by some of its words, its kind or its number", () => {
  expect(keys("nahpui mission")).toEqual(["216"]);
  expect(keys("265")).toEqual(["265"]);
  expect(keys("nothing")).toEqual([]);
});

test("signs in a name need not be typed", () => {
  expect(keys("urgozs")).toEqual(["266"]);
});

test("what begins with the typed word comes first", () => {
  expect(matching([maps[3]!, option("1", "Quarter")], "quarter").map(({ name }) => name)).toEqual(["Quarter", "The Quarter"]);
});

test("all are listed as long as nothing is typed", () => {
  expect(keys(" ")).toEqual(["265", "216", "266", "30"]);
});
