import { gunzipSync, gzipSync } from "node:zlib";
import { eq } from "drizzle-orm";
import { beforeAll, beforeEach, expect, test } from "vitest";
import { forget, type Who } from "../server/auth";
import { everythingOf } from "../server/mine";
import { allRecordings, dropRecording, keepRecording, markRecording, openRecording, readRecording, recordingsOf, sumOfRecordings, take } from "../server/recordings";
import { openOwn, type Store } from "../server/store/open";
import { recording, recordingPart, user } from "../server/store/tables";

let store: Store;
beforeAll(async () => void (store = await openOwn()));
const who = (id: string, isAdmin = false): Who => ({ id, name: id.toUpperCase(), email: null, isAdmin });
const [ann, bob, root] = [who("ann"), who("bob"), who("root", true)];
beforeEach(async () => {
  await store.delete(user);
  await store.insert(user).values([ann, bob, root].map(({ id, name }) => ({ id, name, email: `${id}@mail.example` })));
});

const CLOCK = Date.UTC(2026, 11, 27, 20);
// As crates/gw-record/src/entry.rs writes them
const start = { t: 0, is: "start", format: "Rust4GW recording", version: 1, clock: CLOCK, bot: null, file: null, program: "0.9.0" };
const RUN = [
  start,
  { t: 100, is: "map", id: 303, name: "The Marketplace", explorable: false },
  { t: 9_000, is: "map", id: 239, name: "Wajjun Bazaar", explorable: true },
  { t: 9_100, is: "party", hard_mode: true, members: [] },
  { t: 9_200, is: "seen", agent: 1, side: "me", model: 0, level: 20, profession: "ritualist", boss: false },
  { t: 10_000, is: "seen", agent: 7, side: "foe", model: 4219, level: 26, profession: "assassin", boss: false },
  { t: 11_000, is: "seen", agent: 8, side: "foe", model: 4219, level: 26, profession: "assassin", boss: false },
  { t: 12_000, is: "seen", agent: 7, side: "foe", model: 4219, level: 26, profession: "assassin", boss: false },
  { t: 20_000, is: "died", agent: 7 },
  { t: 20_500, is: "died", agent: 1 },
  { t: 21_000, is: "vanquish", killed: 1, left: 1 },
  { t: 69_000, is: "end", error: null },
];
const text = (lines: object[]) => lines.map((it) => JSON.stringify(it)).join("\n") + "\n";
async function* linesOf(all: string) {
  yield* all.split("\n");
}
const read = (all: string) => readRecording(linesOf(all), CLOCK);
const bodyOf = (packed: Uint8Array) => new Blob([packed as Uint8Array<ArrayBuffer>]).stream();
const send = (me: Who, all: string, name = "2026-12-27_21-00-00.123_by hand_10828.jsonl") => keepRecording(store, me.id, { name, body: bodyOf(gzipSync(all)) });
const got = async (me: Who, id: string) => {
  const file = await openRecording(store, me, id);
  return file && gunzipSync(Buffer.from(await new Response(file.body).arrayBuffer())).toString();
};

test("a recording tells what was played on each map with foes", async () => {
  const cleared = [{ t: 80_000, is: "map", id: 200, explorable: true }, { t: 80_100, is: "party", hard_mode: false, members: [] }, { t: 81_000, is: "seen", agent: 3, side: "foe" }, { t: 90_000, is: "died", agent: 3 }, { t: 90_000, is: "vanquish", killed: 1, left: 0 }, { t: 110_000, is: "end", error: null }];
  const wajjun = { map: 239, isHard: true, seconds: 60, foes: 2, killed: 1, isCleared: false };
  expect(await read(text(RUN))).toEqual({ playedAt: CLOCK, visits: [wajjun] });
  expect((await read(text([...RUN.slice(0, -1), ...cleared]))).visits).toEqual([{ ...wajjun, seconds: 71 }, { map: 200, isHard: false, seconds: 30, foes: 1, killed: 1, isCleared: true }]);
});

test("the last line can be cut off, but no other one", async () => {
  const cut = text(RUN.slice(0, -1));
  expect((await read(`${cut}{"t":690`)).visits).toHaveLength(1);
  await expect(read(`${cut}{"t":690\n${JSON.stringify(RUN.at(-1))}`)).rejects.toThrow("damaged");
});

test("what is no recording is refused, and says why", async () => {
  await expect(read("")).rejects.toThrow("not a recording");
  await expect(read("Dear diary")).rejects.toThrow("not a recording");
  await expect(read(text(RUN.slice(1)))).rejects.toThrow("not a recording");
  await expect(read(text([{ ...start, version: 2 }, ...RUN.slice(1)]))).rejects.toThrow("newer version");
  await expect(read(text([{ ...start, clock: CLOCK + 3 * 86_400_000 }, ...RUN.slice(1)]))).rejects.toThrow("not a recording");
  await expect(read(text(RUN.slice(0, 5)))).rejects.toThrow("No foe");
  // Not packed at all, and cut off on the way
  await expect(keepRecording(store, ann.id, { name: "a.jsonl", body: bodyOf(Buffer.from(text(RUN))) })).rejects.toThrow("damaged");
  await expect(keepRecording(store, ann.id, { name: "a.jsonl", body: bodyOf(gzipSync(text(RUN)).subarray(0, 200)) })).rejects.toThrow("damaged");
  await expect(keepRecording(store, ann.id, { name: "a.jsonl", body: null })).rejects.toThrow("not a recording");
  expect(await store.select().from(recording)).toEqual([]);
});

test("a file that is too large is not read to its end", async () => {
  let sent = 0;
  const endless = new ReadableStream<Uint8Array>({ pull: (to) => (sent++, to.enqueue(new Uint8Array(1_000))) });
  await expect(take(endless, 10_000)).rejects.toMatchObject({ status: 413 });
  expect(sent).toBeLessThan(20);
});

test("the file comes back as it was sent, also in several pieces", async () => {
  // It hardly gets smaller, so that it needs more than one piece of a megabyte
  const noise = Array.from({ length: 1_500 }, (_, at) => ({ t: 30_000 + at, is: "message", level: "info", text: Buffer.from(crypto.getRandomValues(new Uint8Array(1_200))).toString("base64") }));
  const long = text([...RUN.slice(0, -1), ...noise]);
  const { id, size } = await send(ann, long);
  expect(size).toBeGreaterThan(1024 * 1024);
  expect((await store.select({ number: recordingPart.number }).from(recordingPart)).length).toBeGreaterThan(1);
  expect(await got(ann, id)).toBe(long);
});

test("only who has sent it and the admins get it, see it and can delete it", async () => {
  const { id } = await send(ann, text(RUN));
  expect(await got(bob, id)).toBeNull();
  expect(await got(root, id)).toBe(text(RUN));
  expect(await recordingsOf(store, bob.id)).toEqual([]);
  await dropRecording(store, bob, id);
  expect(await recordingsOf(store, ann.id)).toHaveLength(1);
  await dropRecording(store, ann, id);
  expect(await got(ann, id)).toBeNull();
  expect(await store.select().from(recordingPart)).toEqual([]);

  const again = await send(ann, text(RUN));
  await dropRecording(store, root, again.id);
  expect(await recordingsOf(store, ann.id)).toEqual([]);
});

test("the same recording is only taken once, whatever its file is called", async () => {
  await send(ann, text(RUN));
  await expect(send(ann, text(RUN), "copy.jsonl")).rejects.toThrow("already");
  await expect(send(bob, text(RUN))).rejects.toThrow("already");
  expect(await store.select().from(recordingPart)).toHaveLength(1);
});

test("a name cannot lead out of the folder that it is saved in", async () => {
  const names = ["../../.bashrc", "C:\\Users\\ann\\2026-12-27_by hand_1.jsonl", "\u202e\n.jsonl", 'a"; b.jsonl'];
  const kept: string[] = [];
  for (const [at, name] of names.entries()) kept.push((await send(ann, text([...RUN, { t: 70_000 + at, is: "chest" }]), name)).name);
  expect(kept).toEqual(["bashrc.jsonl", "C Users ann 2026-12-27_by hand_1.jsonl", "recording.jsonl", "a b.jsonl"]);
});

test("admins see what waits for them first, and whose it is", async () => {
  const [first, second] = [await send(ann, text(RUN)), await send(bob, text([...RUN, { t: 70_000, is: "chest" }]))];
  await markRecording(store, { id: second.id, isUsed: true });
  expect((await allRecordings(store)).map(({ id, by, isUsed }) => ({ id, by, isUsed }))).toEqual([
    { id: first.id, by: "ANN", isUsed: false },
    { id: second.id, by: "BOB", isUsed: true },
  ]);
  expect(await sumOfRecordings(store)).toEqual({ all: 2, waiting: 1, size: first.size + second.size });
});

test("somebody can take along all that is known of them, and with the account everything goes", async () => {
  const { id } = await send(ann, text(RUN));
  expect(await everythingOf(store, ann)).toMatchObject({ account: ann, recordings: [{ id }] });
  expect((await everythingOf(store, bob)).recordings).toEqual([]);
  await forget(store, ann.id);
  expect(await store.select().from(recording).where(eq(recording.id, id))).toEqual([]);
  expect(await store.select().from(recordingPart)).toEqual([]);
});
