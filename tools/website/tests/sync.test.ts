import { beforeEach, expect, test, vi } from "vitest";
import { syncOnce } from "../src/account/sync";
import { MOST_OF_KIND, type Answered, type Asked } from "../src/account/things";
import { arrive, hearArrived, keep, readKept } from "../src/site/kept";
import { readOwned, tick } from "../src/site/owned";
import { allOf, asked, sync } from "../server/kept";
import { openOwn, type Store } from "../server/store/open";
import { kept, user } from "../server/store/tables";

const store: Store = await openOwn();
const TEAMS = "build-editor.saved";
const WAYS = "route-planner.saved";
const HAVE = "site.have";
const ELITES = "site.elites";

class Device {
  #kept = new Map<string, string>();
  getItem = (key: string) => this.#kept.get(key) ?? null;
  setItem = (key: string, value: string) => void this.#kept.set(key, value);
  removeItem = (key: string) => void this.#kept.delete(key);
}
let pc: Device;
let phone: Device;
beforeEach(async () => {
  pc = new Device();
  phone = new Device();
  await store.delete(user);
  await store.insert(user).values([
    { id: "ann", name: "Ann", email: "ann@mail.example" },
    { id: "bob", name: "Bob", email: "bob@mail.example" },
  ]);
});

const on = <T,>(device: Device, act: () => T): T => {
  vi.stubGlobal("localStorage", device);
  return act();
};
/** Goes through JSON and through the check of the server, as in reality. */
const send = (me: string) => async (it: Asked): Promise<Answered> => JSON.parse(JSON.stringify(await sync(store, me, asked.parse(JSON.parse(JSON.stringify(it))) as Asked))) as Answered;
const syncing = (device: Device, me = "ann") => on(device, () => syncOnce(me, send(me)));
const team = (name: string, skill = 1) => ({ name, members: [{ name: "You", skills: [skill] }] });
const teams = (device: Device) => on(device, () => (readKept(TEAMS) as ReturnType<typeof team>[] | null)?.map((it) => `${it.name}: ${it.members[0]!.skills}`) ?? []);

test("what is saved on one device is on the other one, and so is what is changed and deleted there", async () => {
  on(pc, () => keep(TEAMS, [team("Spirits"), team("Minions")]));
  on(pc, () => keep(WAYS, [{ name: "Short", map: 239 }, { name: "Short", map: 200 }]));
  await syncing(pc);
  await syncing(phone);
  expect(teams(phone)).toEqual(["Minions: 1", "Spirits: 1"]);
  expect(on(phone, () => readKept(WAYS))).toHaveLength(2);

  on(phone, () => keep(TEAMS, [team("Spirits", 2)]));
  await syncing(phone);
  await syncing(pc);
  expect(teams(pc)).toEqual(["Spirits: 2"]);
});

test("a team that both have changed is there twice", async () => {
  on(pc, () => keep(TEAMS, [team("Spirits")]));
  await syncing(pc);
  await syncing(phone);
  on(pc, () => keep(TEAMS, [team("Spirits", 2)]));
  on(phone, () => keep(TEAMS, [team("Spirits", 3)]));
  await syncing(pc);
  await syncing(phone);
  await syncing(pc);
  for (const it of [pc, phone]) expect(teams(it)).toEqual(["Spirits: 2", "Spirits (2): 3"]);
});

test("two devices that had teams before somebody signed in have all of them afterwards", async () => {
  on(pc, () => keep(TEAMS, [team("Spirits", 1), team("Same", 5)]));
  on(phone, () => keep(TEAMS, [team("Spirits", 2), team("Same", 5), team("Phone", 4)]));
  await syncing(pc);
  await syncing(phone);
  await syncing(pc);
  for (const it of [pc, phone]) expect(teams(it)).toEqual(["Phone: 4", "Same: 5", "Spirits: 1", "Spirits (2): 2"]);
});

test("a team that one has deleted and the other one has changed stays", async () => {
  on(pc, () => keep(TEAMS, [team("Spirits")]));
  await syncing(pc);
  await syncing(phone);
  on(pc, () => keep(TEAMS, []));
  on(phone, () => keep(TEAMS, [team("Spirits", 7)]));
  await syncing(pc);
  await syncing(phone);
  await syncing(pc);
  for (const it of [pc, phone]) expect(teams(it)).toEqual(["Spirits: 7"]);
});

test("ticked elites are added up, and of the rest the account is right the first time and the last change later", async () => {
  on(pc, () => (keep(ELITES, ["ether-renewal"]), keep(HAVE, { play: "monk" })));
  on(phone, () => (keep(ELITES, ["energy-surge"]), keep(HAVE, { play: "ranger" })));
  await syncing(pc);
  await syncing(phone);
  await syncing(pc);
  for (const it of [pc, phone]) {
    expect(on(it, () => [...(readKept(ELITES) as string[])].sort())).toEqual(["energy-surge", "ether-renewal"]);
    expect(on(it, () => readKept(HAVE))).toEqual({ play: "monk" });
  }
  on(phone, () => keep(HAVE, { play: "ranger" }));
  await syncing(phone);
  await syncing(pc);
  expect(on(pc, () => readKept(HAVE))).toEqual({ play: "ranger" });
});

test("what was done in the game is in the account too, and each tick stays", async () => {
  on(pc, () => (tick("vanquished", ["ferndale", "arborstone"], true), tick("hardMissions", "vizunah-square", true)));
  on(phone, () => (tick("vanquished", "ferndale", true), tick("vanquished", "maishang-hills", true), tick("runes", "gwen.chest.rune-of-superior-vigor", true)));
  await syncing(pc);
  await syncing(phone);
  await syncing(pc);
  for (const it of [pc, phone]) {
    expect(on(it, () => [...readOwned("vanquished")].sort())).toEqual(["arborstone", "ferndale", "maishang-hills"]);
    expect(on(it, () => [...readOwned("hardMissions"), ...readOwned("runes")])).toEqual(["vizunah-square", "gwen.chest.rune-of-superior-vigor"]);
  }
  on(phone, () => tick("vanquished", "ferndale", false));
  await syncing(phone);
  await syncing(pc);
  expect(on(pc, () => readOwned("vanquished"))).toEqual(new Set(["arborstone", "maishang-hills"]));
});

test("a page hears only of what is different, and what it does in the meantime is not lost", async () => {
  on(pc, () => keep(TEAMS, [team("Spirits")]));
  await syncing(pc);
  const heard: string[] = [];
  const end = hearArrived((key) => heard.push(key));
  await syncing(pc);
  expect(heard).toEqual([]);

  on(phone, () => keep(TEAMS, [team("Phone")]));
  await syncing(phone);
  const slow = async (it: Asked) => {
    const answer = await send("ann")(it);
    if (it.put.length === 0) keep(TEAMS, [team("Spirits"), team("New")]);
    return answer;
  };
  await on(pc, () => syncOnce("ann", slow));
  end();
  expect(heard).toContain(TEAMS);
  expect(teams(pc)).toEqual(["New: 1", "Phone: 1", "Spirits: 1"]);
});

test("somebody else gets nothing of it", async () => {
  on(pc, () => keep(TEAMS, [team("Spirits")]));
  await syncing(pc);
  await syncing(phone, "bob");
  expect(teams(phone)).toEqual([]);
  expect(await allOf(store, "bob")).toEqual([]);
});

test("if the database was lost, a device brings back what it has", async () => {
  on(pc, () => keep(TEAMS, [team("Spirits"), team("Minions")]));
  await syncing(pc);
  on(pc, () => keep(TEAMS, [team("Minions")]));
  await syncing(pc);
  await store.delete(kept);
  await syncing(pc);
  await syncing(phone);
  expect(teams(phone)).toEqual(["Minions: 1"]);
});

test("there is an end to what an account takes", async () => {
  const huge = { ...team("Huge"), note: "x".repeat(70_000) };
  on(pc, () => keep(TEAMS, [huge, team("Spirits")]));
  await syncing(pc);
  await syncing(phone);
  expect(teams(phone)).toEqual(["Spirits: 1"]);
  // It is still there where it was made
  on(phone, () => keep(TEAMS, [team("Spirits", 2)]));
  await syncing(phone);
  await syncing(pc);
  expect(teams(pc)).toEqual(["Huge: 1", "Spirits: 2"]);

  const put = Array.from({ length: 101 }, (_, at) => ({ kind: "team" as const, key: `${at}`, value: {}, base: 0 }));
  const batch = (from: number) => put.map((it) => ({ ...it, key: `${from}-${it.key}` }));
  for (let at = 0; at < 4; at++) await sync(store, "bob", { since: 0, put: batch(at) });
  await expect(sync(store, "bob", { since: 0, put: batch(5) })).rejects.toThrow(String(MOST_OF_KIND));
  expect(await allOf(store, "bob")).toHaveLength(404);
  expect(asked.safeParse({ since: 0, put: [{ kind: "team", key: "a", value: huge, base: 0 }] }).success).toBe(false);
});

test("what is deleted in the account is gone here as well", () => {
  on(pc, () => (keep(HAVE, { play: "monk" }), arrive(HAVE, null)));
  expect(on(pc, () => readKept(HAVE))).toBeNull();
});
