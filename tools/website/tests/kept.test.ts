// What the browser keeps, with a stand-in for its database.

import "fake-indexeddb/auto";
import { beforeEach, expect, test, vi } from "vitest";
import { IDBFactory } from "fake-indexeddb";

/** The page is opened again: nothing is left of it but what the browser has kept. */
async function opened() {
  vi.resetModules();
  return (await import("../src/site/kept")).Shelf<{ runs: number[] }>;
}
beforeEach(() => {
  globalThis.indexedDB = new IDBFactory();
});

test("what was kept is there when the page is opened again", async () => {
  const before = new (await opened())("teams", { most: 5, version: 1 });
  await before.keep("wajjun-bazaar", { runs: [1, 2] });
  const after = new (await opened())("teams", { most: 5, version: 1 });
  expect(await after.read("wajjun-bazaar")).toEqual({ runs: [1, 2] });
  expect(await after.read("ferndale")).toBeNull();
});

test("only the newest things stay, and those of other shelves are not touched", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  const Shelf = await opened();
  const [some, other] = [new Shelf("teams", { most: 2, version: 1 }), new Shelf("ways", { most: 2, version: 1 })];
  await other.keep("a", { runs: [] });
  for (const [at, key] of ["a", "b", "a", "c"].entries()) {
    vi.setSystemTime(1_000 * (at + 1));
    await some.keep(key, { runs: [at] });
  }
  vi.useRealTimers();
  expect(await some.keys()).toEqual(["c", "a"]);
  expect(await some.read("a")).toEqual({ runs: [2] });
  expect(await some.read("b")).toBeNull();
  expect(await other.keys()).toEqual(["a"]);
});

test("many changes in a row end with the last one, also those that come while something is written", async () => {
  const shelf = new (await opened())("teams", { most: 5, version: 1 });
  const all = [shelf.keep("a", { runs: [1] }), shelf.keep("b", { runs: [1] })];
  await Promise.resolve();
  for (let runs = 2; runs <= 20; runs++) all.push(shelf.keep("a", { runs: [runs] }));
  expect(await shelf.read("a")).toEqual({ runs: [20] });
  await Promise.all(all);
  const after = new (await opened())("teams", { most: 5, version: 1 });
  expect(await after.read("a")).toEqual({ runs: [20] });
  expect(await after.read("b")).toEqual({ runs: [1] });
});

test("things of another version are not read, and go with the next change", async () => {
  const Shelf = await opened();
  await new Shelf("teams", { most: 5, version: 1 }).keep("a", { runs: [1] });
  const next = new Shelf("teams", { most: 5, version: 2 });
  expect(await next.read("a")).toBeNull();
  expect(await next.keys()).toEqual([]);
  await next.keep("b", { runs: [2] });
  expect(await new Shelf("teams", { most: 5, version: 1 }).keys()).toEqual([]);
});

test("a browser that keeps nothing still lets the page work", async () => {
  // A private window of some browsers
  globalThis.indexedDB = { open: () => { throw new Error("The operation is insecure."); } } as unknown as IDBFactory;
  const shelf = new (await opened())("teams", { most: 5, version: 1 });
  await shelf.keep("a", { runs: [1] });
  expect(await shelf.read("a")).toBeNull();
  expect(await shelf.keys()).toEqual([]);
});
