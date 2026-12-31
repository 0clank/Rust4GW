import { gunzipSync, gzipSync } from "node:zlib";
import { eq } from "drizzle-orm";
import { beforeAll, beforeEach, expect, test, vi } from "vitest";
import type { Who } from "../server/auth";
import { allFilms, dropFilm } from "../server/films";
import { getFilm, getStage, sendFilm } from "../server/films-here";
import { openOwn, type Store } from "../server/store/open";
import { film, filmPart, user } from "../server/store/tables";

const now = vi.hoisted(() => ({ store: null as unknown, me: null as unknown }));
vi.mock("../server/store/open", async (all) => ({ ...(await all<object>()), theStore: async () => now.store }));
vi.mock("../server/auth", async (all) => ({ ...(await all<object>()), whoIs: async () => now.me }));
vi.mock("../server/answers", async () => {
  const [{ stagesIn }, { findHome }] = await Promise.all([import("../server/stage"), import("../server/home")]);
  const stage = stagesIn(findHome());
  return { answers: () => ({ stage }) };
});

let store: Store;
beforeAll(async () => void (now.store = store = await openOwn()));
const who = (id: string, isAdmin: boolean): Who => ({ id, name: id.toUpperCase(), email: null, isAdmin });
const [ann, root] = [who("ann", false), who("root", true)];
beforeEach(async () => {
  await store.delete(user);
  await store.insert(user).values([ann, root].map(({ id, name }) => ({ id, name, email: `${id}@mail.example` })));
  now.me = root;
});

const made = (seed = 3, more: object = {}) => ({
  format: 1,
  name: "Vizunah Square",
  team: { name: "Spirits", map: 215, mode: "hard", members: [{ name: "You" }] },
  run: {
    is: "run", seed, seconds: 190, error: null, is_farm: false, killed: 4, left: 0, maps: [[0, 215]],
    mission: { won: null, reward: null, lost: { at: 163.4, why: "Master Togo died" }, goals: [], steps: [] },
  },
  film: { is: "film", seed, who: [{ id: 1, side: "party", way: [[0, 10, 20, 0]], health: [[0, 100]] }], doors: [[0, 7, true]], shots: [] },
  ...more,
});
const post = (body: BodyInit | null) => sendFilm(new Request("http://here/api/films", { method: "POST", body }));
const send = async (it: object) => {
  const answer = await post(gzipSync(JSON.stringify(it)));
  return { status: answer.status, ...((await answer.json()) as { id?: string; error?: string }) };
};
const ask = (id: string) => getFilm(new Request(`http://here/api/films/${id}`), id);

test("only admins can send and open films and the land for them, also with a link", async () => {
  const { id } = await send(made());
  expect((await ask(id!)).status).toBe(200);
  const stage = await getStage(new Request("http://here/api/films/stage/215"), "215");
  expect(stage.status).toBe(200);
  expect(JSON.parse(gunzipSync(Buffer.from(await stage.arrayBuffer())).toString())).toMatchObject({ map: 215, region: "Kaineng City" });
  for (const [me, status] of [[ann, 403], [null, 401]] as const) {
    now.me = me;
    const answers = [await ask(id!), await getStage(new Request("http://here/api/films/stage/215"), "215"), await post(gzipSync(JSON.stringify(made(4))))];
    for (const answer of answers) {
      expect(answer.status).toBe(status);
      expect(answer.headers.get("cache-control")).toContain("no-store");
      expect(Object.keys((await answer.json()) as object)).toEqual(["error"]);
    }
    // It does not even say whether there is such a film
    expect((await ask("nothing")).status).toBe(status);
  }
  expect(await store.select().from(film)).toHaveLength(1);
});

test("a film comes back as it was sent, in pieces, and the list tells how it ended", async () => {
  // Two pieces of 1 MB and a bit: numbers that cannot be packed well
  let chance = 1;
  const shots = Array.from({ length: 90_000 }, () => Array.from({ length: 6 }, () => (chance = (chance * 48_271) % 2_147_483_647)));
  const whole = made(3, { film: { ...made().film, shots } });
  const { id } = await send(whole);
  expect((await store.select().from(filmPart).where(eq(filmPart.filmId, id!))).length).toBeGreaterThan(2);
  const answer = await ask(id!);
  expect(answer.headers.get("content-encoding")).toBe("gzip");
  const bytes = Buffer.from(await answer.arrayBuffer());
  expect(bytes.length).toBe(Number(answer.headers.get("content-length")));
  expect(JSON.parse(gunzipSync(bytes).toString())).toEqual(whole);
  expect(await allFilms(store)).toMatchObject([{ id, name: "Vizunah Square", map: 215, mode: "hard", team: "Spirits", isSuccess: false, end: "Lost, because Master Togo died", seconds: 163, by: "ROOT" }]);
});

test("the same film is only kept once, and a deleted one is gone with all its pieces", async () => {
  const { id } = await send(made());
  expect(await send(made())).toEqual({ status: 200, id });
  expect((await send(made(4))).id).not.toBe(id);
  await dropFilm(store, id!);
  expect((await ask(id!)).status).toBe(404);
  expect(await store.select().from(filmPart).where(eq(filmPart.filmId, id!))).toEqual([]);
  expect(await allFilms(store)).toHaveLength(1);
});

test("what is no film is refused", async () => {
  const packed = gzipSync(JSON.stringify(made()));
  const wrong: (BodyInit | null)[] = [null, "Dear diary", packed.subarray(0, 100), gzipSync("{}")];
  for (const body of wrong) expect((await post(body)).status).toBe(400);
  // Of a later format, without anybody in it, and of two runs
  for (const it of [made(3, { format: 2 }), made(3, { film: { ...made().film, who: [] } }), made(3, { film: made(4).film })]) expect((await send(it)).status).toBe(400);
  expect(await store.select().from(film)).toEqual([]);
});

test("a map without a ground is said to be unknown", async () => {
  for (const map of ["1", "215; drop", "-1"]) expect((await getStage(new Request("http://here/"), map)).status).toBe(404);
});
