import { afterEach, expect, test, vi } from "vitest";
import { download, secondsLeft, sizeOf, wordsLeft, type Progress } from "../src/site/download";

afterEach(() => vi.unstubAllGlobals());

const answers = (answer: Response) => vi.stubGlobal("fetch", async () => answer);
const inParts = (...parts: number[][]) =>
  new ReadableStream({
    start(to) {
      for (const part of parts) to.enqueue(new Uint8Array(part));
      to.close();
    },
  });

test("tells how much of a file is there and puts its parts together", async () => {
  answers(new Response(inParts([1, 2, 3], [4]), { headers: { "content-length": "4" } }));
  const told: Progress[] = [];
  expect(await download("world.db", (progress) => told.push(progress))).toEqual(new Uint8Array([1, 2, 3, 4]));
  expect(told).toEqual([{ done: 0, total: 4 }, { done: 3, total: 4 }, { done: 4, total: 4 }]);
});

test("does not promise a length that is that of the packed file", async () => {
  answers(new Response(inParts([1, 2, 3]), { headers: { "content-length": "2", "content-encoding": "gzip" } }));
  const told: Progress[] = [];
  await download("world.db", (progress) => told.push(progress));
  expect(told.at(-1)).toEqual({ done: 3, total: null });
});

test("knows the length of a packed file if the server says how long it is unpacked", async () => {
  answers(new Response(inParts([1, 2, 3]), { headers: { "content-length": "2", "content-encoding": "gzip", "x-unpacked-size": "6" } }));
  const told: Progress[] = [];
  await download("foes.json", (progress) => told.push(progress));
  expect(told.at(-1)).toEqual({ done: 3, total: 6 });
});

test("a missing file is no error", async () => {
  answers(new Response("", { status: 404 }));
  expect(await download("ground.db", () => {})).toBeNull();
});

test("says sizes in megabytes, and small ones in kilobytes", () => {
  expect(sizeOf({ done: 14_000_000, total: 22_548_480 })).toBe("14.0 of 22.5 MB");
  expect(sizeOf({ done: 1_250_000, total: null })).toBe("1.3 MB");
  expect(sizeOf({ done: 12_400, total: 77_626 })).toBe("12 of 78 KB");
  expect(sizeOf({ done: 200_000, total: 2_072_725 })).toBe("0.2 of 2.1 MB");
  expect(sizeOf({ done: 25_454, total: null })).toBe("25 KB");
});

test("works out the rest from the speed so far", () => {
  // 30 of 120 in 2 seconds, so 90 take 6
  const all = [{ done: 20, total: 80 }, { done: 10, total: 40 }];
  expect(secondsLeft(all, 2)).toBe(6);
  expect(secondsLeft(all, 0.1)).toBeNull();
  expect(secondsLeft([...all, { done: 1, total: null }], 2)).toBeNull();
});

test("says the time that is left in seconds or minutes", () => {
  expect(wordsLeft(1)).toBe("About 1 second left. ");
  expect(wordsLeft(12)).toBe("About 12 seconds left. ");
  expect(wordsLeft(297)).toBe("About 5 minutes left. ");
  expect(wordsLeft(0) + wordsLeft(null)).toBe("");
});
