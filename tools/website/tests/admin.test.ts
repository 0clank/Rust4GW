import { mkdtemp, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { beforeAll, beforeEach, expect, test } from "vitest";
import { changeUser, isAdminCode, judge, lastBackup, listReported, listUsers, makeAdmin, overview } from "../server/admin";
import { authFor, madeUpEmail, whoIs, type Auth } from "../server/auth";
import { tally, writeCounts } from "../server/counting";
import { listShared, oneShared, reportShared, share } from "../server/shared";
import { openOwn, type Store } from "../server/store/open";
import { counted, session, user } from "../server/store/tables";
import { bytes, lasting, topOf } from "../src/admin/admin";
import { game, player, skill, team } from "./facts";

const HOME = "https://builds.example.com";
let store: Store;
let auth: Auth;
beforeAll(async () => {
  store = await openOwn();
  auth = authFor(store, { secret: "a secret that is only for these tests", discord: null, send: null });
});
beforeEach(async () => {
  await store.delete(user);
  await store.delete(counted);
});

/** Makes an account, and gives the cookie of whoever is signed in with it. */
async function signUp(name: string): Promise<{ id: string; headers: Headers }> {
  const request = new Request(`${HOME}/api/auth/sign-up/email`, {
    method: "POST",
    headers: { "content-type": "application/json", origin: HOME },
    body: JSON.stringify({ name, email: `${name.toLowerCase()}@mail.example`, password: "long password" }),
  });
  const answer = await auth.handler(request);
  expect(answer.status).toBe(200);
  const headers = new Headers({ cookie: answer.headers.getSetCookie().map((it) => it.split(";")[0]).join("; ") });
  return { id: (await whoIs(async () => auth, headers))!.id, headers };
}
const signIn = (name: string) =>
  auth.handler(
    new Request(`${HOME}/api/auth/sign-in/email`, {
      method: "POST",
      headers: { "content-type": "application/json", origin: HOME },
      body: JSON.stringify({ email: `${name.toLowerCase()}@mail.example`, password: "long password" }),
    }),
  );
const who = (headers: Headers) => whoIs(async () => auth, headers);
const spirits = { ...team([player("ritualist", { skills: [skill("Signet of Spirits").id, 0, 0, 0, 0, 0, 0, 0] })]), name: "Spirits" };
const row = async (id: string) => (await listUsers(store, { text: "" })).find((it) => it.id === id);

test("only the code of the server makes an admin, and without a code nobody becomes one", () => {
  const env = { ADMIN_CODE: "made up by Coolify" };
  expect(isAdminCode("made up by Coolify", env)).toBe(true);
  // Copied with a space
  expect(isAdminCode(" made up by Coolify\n", env)).toBe(true);
  expect(isAdminCode("made up by coolify", env)).toBe(false);
  expect(isAdminCode("", env)).toBe(false);
  for (const none of [{}, { ADMIN_CODE: "" }]) for (const code of ["", "undefined"]) expect(isAdminCode(code, none)).toBe(false);
});

test("an admin makes others admins, and takes it back", async () => {
  const [ann, bob] = [await signUp("Ann"), await signUp("Bob")];
  expect((await who(ann.headers))!.isAdmin).toBe(false);
  await makeAdmin(store, ann.id);
  expect((await who(ann.headers))!.isAdmin).toBe(true);
  await changeUser(store, ann.id, { id: bob.id, change: "make admin" });
  expect((await who(bob.headers))!.isAdmin).toBe(true);
  await changeUser(store, ann.id, { id: bob.id, change: "no admin" });
  expect((await who(bob.headers))!.isAdmin).toBe(false);
});

test("whoever is blocked is signed out, cannot come back, and nothing of them is shown", async () => {
  const [ann, bob] = [await signUp("Ann"), await signUp("Bob")];
  const id = await share(store, game, bob.id, { kind: "team", content: spirits, note: "" });
  await changeUser(store, ann.id, { id: bob.id, change: "block" });
  expect(await who(bob.headers)).toBeNull();
  expect((await signIn("Bob")).status).toBe(403);
  expect(await listShared(store, null, "team")).toEqual([]);
  expect(await oneShared(store, id, null)).toBeNull();
  expect(await row(bob.id)).toMatchObject({ isBlocked: true, shared: 1, seen: null });

  await changeUser(store, ann.id, { id: bob.id, change: "unblock" });
  expect((await signIn("Bob")).status).toBe(200);
  expect(await listShared(store, null, "team")).toHaveLength(1);
});

test("admins cannot lock themselves out", async () => {
  const ann = await signUp("Ann");
  await makeAdmin(store, ann.id);
  for (const change of ["block", "no admin", "delete"] as const) await expect(changeUser(store, ann.id, { id: ann.id, change })).rejects.toThrow("your own");
  expect((await who(ann.headers))!.isAdmin).toBe(true);
});

test("somebody is found by a part of the name or the email", async () => {
  const [ann, bob] = [await signUp("Ann"), await signUp("Bob_1")];
  const names = async (text: string) => (await listUsers(store, { text })).map((it) => it.name);
  expect(await names("nN@mail")).toEqual(["Ann"]);
  expect((await names("mail.example")).sort()).toEqual(["Ann", "Bob_1"]);
  // These mean something else for the database
  expect(await names("_")).toEqual(["Bob_1"]);
  expect(await names("%")).toEqual([]);
  expect(await row(ann.id)).toMatchObject({ email: "ann@mail.example", isConfirmed: false, hasPassword: true, hasDiscord: false });
  await changeUser(store, ann.id, { id: bob.id, change: "confirm" });
  expect(await row(bob.id)).toMatchObject({ isConfirmed: true });
  await changeUser(store, ann.id, { id: bob.id, change: "delete" });
  expect(await row(bob.id)).toBeUndefined();
  // The address that is made up for Discord is of no use to anybody
  await store.insert(user).values({ id: "carl", name: "Carl", email: madeUpEmail("123") });
  expect(await row("carl")).toMatchObject({ email: null });
});

test("a report is there until an admin has decided", async () => {
  const [ann, bob] = [await signUp("Ann"), await signUp("Bob")];
  const id = await share(store, game, bob.id, { kind: "team", content: spirits, note: "" });
  expect(await listReported(store)).toEqual([]);
  const report = async () => reportShared(store, (await who(ann.headers))!, { id, why: "It is rude." });

  await report();
  expect(await listReported(store)).toMatchObject([{ id, name: "Spirits", by: "Bob", isHidden: false, reports: [{ by: "Ann", why: "It is rude." }] }]);
  await judge(store, { id, verdict: "keep" });
  expect(await listReported(store)).toEqual([]);
  expect(await listShared(store, null, "team")).toHaveLength(1);

  await report();
  await judge(store, { id, verdict: "hide" });
  expect(await listShared(store, null, "team")).toEqual([]);
  expect(await listReported(store)).toMatchObject([{ id, isHidden: true, reports: [] }]);
  await judge(store, { id, verdict: "show" });
  expect(await listShared(store, null, "team")).toHaveLength(1);
});

test("the overview counts the days that are asked for, up to today", async () => {
  const now = Date.now();
  const DAY = 86_400_000;
  const about = { version: "v1", backups: join(tmpdir(), "not-there"), has: { discord: false, mail: false, contact: true, bot: "off" as const, post: null } };
  const ann = await signUp("Ann");
  await store.insert(user).values({ id: "old", name: "Old", email: "old@mail.example", createdAt: new Date(now - 40 * DAY) });
  // Was here ten days ago
  await store.insert(session).values({ id: "s", token: "t", userId: "old", expiresAt: new Date(now + DAY), updatedAt: new Date(now - 10 * DAY) });
  for (const [what, count, ago] of [["page /foes", 3, 0], ["page /foes", 2, 6], ["page /", 4, 1], ["page /foes", 9, 7], ["visitor", 5, 0], ["run", 40, 2], ["api foes", 7, 0], ["check same", 2, 0], ["check different", 1, 1]] as const) {
    tally(what, count, now - ago * DAY);
  }
  await writeCounts(store);

  const week = await overview(store, 7, about, now);
  expect(week.days).toHaveLength(7);
  expect(week.days.at(-1)).toBe(new Date(now).toISOString().slice(0, 10));
  expect(week.perDay).toEqual({ visitors: [0, 0, 0, 0, 0, 0, 5], views: [2, 0, 0, 0, 0, 4, 3], users: [0, 0, 0, 0, 0, 0, 1], runs: [0, 0, 0, 0, 40, 0, 0], requests: [0, 0, 0, 0, 0, 0, 7] });
  expect(week.pages).toEqual([{ name: "/foes", count: 5 }, { name: "/", count: 4 }]);
  expect(week.api).toEqual([{ name: "foes", count: 7 }]);
  expect(week.simulation.checks).toEqual({ same: 2, different: 1, failed: 0 });
  expect(week.users).toEqual({ all: 2, recent: 1, active: 1, blocked: 0, password: 1, discord: 0 });
  expect(week.server.backup).toBeNull();
  expect(week.server.database).toBeGreaterThan(100_000);
  expect((await overview(store, 90, about, now)).pages[0]).toEqual({ name: "/foes", count: 14 });
  await changeUser(store, ann.id, { id: "old", change: "block" });
  expect((await overview(store, 7, about, now)).users.blocked).toBe(1);
});

test("the last complete copy of the database is the one that counts", async () => {
  const folder = await mkdtemp(join(tmpdir(), "backups-"));
  expect(await lastBackup(folder)).toBeNull();
  await writeFile(join(folder, "2026-12-27.dump"), "12345");
  await writeFile(join(folder, "2026-12-26.dump"), "1");
  await writeFile(join(folder, "2026-12-28.dump.new"), "not done");
  expect(await lastBackup(folder)).toMatchObject({ size: 5, count: 2 });
});

test("sizes, times and the top of a chart are easy to read", () => {
  expect([0, 900, 1_536, 41_943_040, 1_610_612_736].map(bytes)).toEqual(["0 bytes", "900 bytes", "1.5 KB", "40 MB", "1.5 GB"]);
  expect([30_000, 60_000, 7_200_000, 86_400_000, 172_800_000].map(lasting)).toEqual(["0 minutes", "1 minute", "2 hours", "24 hours", "2 days"]);
  expect([0, 4, 5, 11, 20, 51, 100, 2_001].map(topOf)).toEqual([4, 4, 5, 20, 20, 100, 100, 5_000]);
});
