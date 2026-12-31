import { randomBytes } from "node:crypto";
import { eq } from "drizzle-orm";
import { beforeAll, beforeEach, expect, test, vi } from "vitest";
import type { Who } from "../server/auth";
import { allFilms, dropFilm } from "../server/films";
import { getFilm } from "../server/films-here";
import { openOwn, type Store } from "../server/store/open";
import { film, filmPart, user } from "../server/store/tables";

const now = vi.hoisted(() => ({ store: null as unknown, me: null as unknown }));
vi.mock("../server/store/open", async (all) => ({ ...(await all<object>()), theStore: async () => now.store }));
vi.mock("../server/auth", async (all) => ({ ...(await all<object>()), whoIs: async () => now.me }));

let store: Store;
beforeAll(async () => void (now.store = store = await openOwn()));
const who = (id: string, isAdmin: boolean): Who => ({ id, name: id.toUpperCase(), email: null, isAdmin });
const [ann, root] = [who("ann", false), who("root", true)];
beforeEach(async () => {
  await store.delete(user);
  await store.insert(user).values([ann, root].map(({ id, name }) => ({ id, name, email: `${id}@mail.example` })));
  now.me = root;
});

/** Films came in pieces of 1 MB. */
const packed = randomBytes(2_500_000);
async function kept(id: string) {
  await store.insert(film).values({ id, userId: root.id, hash: id, name: "Vizunah Square", map: 215, mode: "hard", team: "Spirits", isSuccess: false, ending: "Lost, because Master Togo died", seconds: 163, size: packed.length });
  for (const number of [2, 0, 1]) await store.insert(filmPart).values({ filmId: id, number, bytes: packed.subarray(number * 1_000_000, (number + 1) * 1_000_000) });
}
const ask = (id: string) => getFilm(new Request(`http://here/api/films/${id}`), id);

test("a film that was kept for admins opens only for them, also with a link", async () => {
  await kept("one");
  const answer = await ask("one");
  expect(answer.headers.get("content-encoding")).toBe("gzip");
  expect(answer.headers.get("content-length")).toBe(String(packed.length));
  expect(Buffer.from(await answer.arrayBuffer()).equals(packed)).toBe(true);
  for (const [me, status] of [[ann, 403], [null, 401]] as const) {
    now.me = me;
    // It does not even say whether there is such a film
    for (const id of ["one", "nothing"]) {
      const answer = await ask(id);
      expect(answer.status).toBe(status);
      expect(answer.headers.get("cache-control")).toContain("no-store");
      expect(Object.keys((await answer.json()) as object)).toEqual(["error"]);
    }
  }
});

test("a deleted film is gone with all its pieces", async () => {
  await Promise.all(["one", "two"].map(kept));
  await dropFilm(store, "one");
  expect((await ask("one")).status).toBe(404);
  expect(await store.select().from(filmPart).where(eq(filmPart.filmId, "one"))).toEqual([]);
  expect(await allFilms(store)).toMatchObject([{ id: "two", team: "Spirits", end: "Lost, because Master Togo died", by: "ROOT" }]);
});
