import { afterEach, expect, test, vi } from "vitest";
import { slugOf, type Found, type MapOf } from "../src/site/data";
import { lastDone, linkTo, nameOfMap, readOpen, remember } from "../src/site/now";
import { pageAt } from "../src/site/pages";
import { addressOf, find } from "../src/site/search";

test("an address leads to its page, with and without a slash at the end", () => {
  expect(pageAt("/")).toBe("start");
  expect(pageAt("/build-editor")).toBe("build-editor");
  expect(pageAt("/map-viewer/")).toBe("map-viewer");
  for (const path of ["/start", "/nothing", "/build-editor/one", "/map-viewer//", "//", "/pages/start.html"]) expect(pageAt(path)).toBeNull();
});

test("a question about one thing opens the light page of the map viewer", () => {
  for (const search of ["?drops=plague-idol", "?mode=hard&foe=am-fah-marksman", "?pet=white-tiger", "?npc=kegai&map=wajjun-bazaar"]) {
    expect(pageAt("/map-viewer", search)).toBe("map-places");
  }
  expect(pageAt("/map-viewer", "?map=wajjun-bazaar")).toBe("map-viewer");
  // Other pages have such words for their own filters
  expect(pageAt("/foes", "?drops=plague-idol")).toBe("foes");
  expect(pageAt("/map-places")).toBeNull();
});

test("a name becomes a part of an address", () => {
  expect(slugOf("Sun, the Quivering")).toBe("sun-the-quivering");
  expect(slugOf("Rhea's Crater")).toBe("rheas-crater");
  expect(slugOf('"Incoming!"')).toBe("incoming");
  expect(slugOf("Façonnable")).toBe("faconnable");
});

test("a link only has what is chosen", () => {
  expect(linkTo("items", "plague-idol", { mode: "hard", map: null, kind: "" })).toBe("/items/plague-idol?mode=hard");
  expect(linkTo("foes", null)).toBe("/foes");
});

const all: Found[] = [
  ["map", "jaya-bluffs", "Jaya Bluffs", ""],
  ["map", "wajjun-bazaar", "Wajjun Bazaar", ""],
  ["map", "the-bazaar", "Bazaar", ""],
  ["map", "rheas-crater", "Rhea's Crater", ""],
];

test("the search has the whole name first, then beginnings, and does not care for accents and signs", () => {
  expect(find(all, "bazaar", 9).map((it) => it[1])).toEqual(["the-bazaar", "wajjun-bazaar"]);
  expect(find(all, "RHEAS", 9).map((it) => it[1])).toEqual(["rheas-crater"]);
  expect(find(all, "ba", 1).map((it) => it[1])).toEqual(["the-bazaar"]);
  expect(find(all, "b", 9)).toEqual([]);
  expect(addressOf(all[0]!)).toBe("/map-viewer?map=jaya-bluffs");
});

test("only maps that need it say what they are", () => {
  const map = (what: MapOf["what"]) => nameOfMap({ name: "Nahpui Quarter", what } as MapOf);
  expect(map("area")).toBe("Nahpui Quarter");
  expect(map("mission")).toBe("Nahpui Quarter, mission");
});

afterEach(() => vi.unstubAllGlobals());

function store(kept: Record<string, unknown>) {
  const all = new Map(Object.entries(kept).map(([key, value]) => [key, JSON.stringify(value)]));
  vi.stubGlobal("localStorage", { getItem: (key: string) => all.get(key) ?? null, setItem: (key: string, value: string) => void all.set(key, value) });
}

test("what was done last comes first, only once, and leads nowhere else", () => {
  store({ "site.last": [{ tool: "build-editor", title: "Bad", note: "", link: "https://example.com" }, { tool: "build-editor", title: "Bad too", note: "", link: "//example.com" }, 7] });
  expect(lastDone()).toEqual([]);
  const done = (title: string, note: string) => remember({ tool: "map-viewer", title, note, link: `/map-viewer?map=${title}` });
  done("Cantha", "one");
  done("Elona", "two");
  done("Cantha", "three");
  expect(lastDone().map((it) => [it.title, it.note])).toEqual([["Cantha", "three"], ["Elona", "two"]]);
});

test("a kept team that cannot be read is no team", () => {
  for (const team of [null, "text", { name: "No members" }, { members: [] }]) {
    store({ "build-editor.open": team });
    expect(readOpen()).toBeNull();
  }
  store({ "build-editor.open": { name: "Mine", members: [{ name: "Gwen", profession: "mesmer", skills: [1, 0] }, null] } });
  expect(readOpen()?.members[1]).toEqual({ name: "", profession: "", skills: [] });
});
