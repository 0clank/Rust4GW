import { eq } from "drizzle-orm";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { authFor, forget, keysFrom, linkForPassword, whoIs, type Auth } from "../server/auth";
import type { Mail } from "../server/mail";
import { openOwn, type Store } from "../server/store/open";
import { account, kept, session, user, verification } from "../server/store/tables";

const KEYS = { discord: { id: "the-app", secret: "of the app" }, secret: "for the cookies, long enough to be one", send: null };
const PASSWORD = "a long password";
let store: Store;
/** Without emails, as long as Coolify was not told who sends them. */
let auth: Auth;
beforeAll(async () => {
  store = await openOwn();
  auth = authFor(store, KEYS);
});
afterEach(() => void vi.unstubAllGlobals());

const HOME = "https://site.example";
const cookiesOf = (answer: Response) =>
  answer.headers.getSetCookie().filter((it) => !it.includes("Max-Age=0")).map((it) => it.split(";")[0]!).join("; ");
const ask = (path: string, body: object, { cookie = "", by = auth } = {}) =>
  by.handler(new Request(`${HOME}/api/auth${path}`, { method: "POST", headers: { "content-type": "application/json", origin: HOME, cookie }, body: JSON.stringify(body) }));
const who = (cookie: string) => whoIs(async () => auth, new Headers({ cookie }));

/** What Discord answers. */
function discordSays(person: { id: string; username: string; global_name: string | null }) {
  vi.stubGlobal("fetch", async (address: string | URL | Request) => {
    const url = decodeURIComponent(String(address instanceof Request ? address.url : address));
    if (url.endsWith("/oauth2/token")) return Response.json({ access_token: "key to Discord", refresh_token: "another key", expires_in: 604_800, token_type: "Bearer", scope: "identify" });
    if (url.endsWith("/users/@me")) return Response.json({ ...person, avatar: "a_1", discriminator: "0" });
    throw new Error(`Nobody should ask ${url}`);
  });
}

/** Goes to Discord and comes back. With a cookie, it is added to the account of that one. */
async function withDiscord(cookie = ""): Promise<Response> {
  const begin = await ask(cookie ? "/link-social" : "/sign-in/social", { provider: "discord", callbackURL: "/build-editor" }, { cookie });
  const there = new URL(((await begin.json()) as { url: string }).url);
  expect(there.origin + there.pathname).toBe("https://discord.com/api/oauth2/authorize");
  expect(there.searchParams.get("scope")).toBe("identify");
  expect(there.searchParams.get("redirect_uri")).toBe(`${HOME}/api/auth/callback/discord`);
  const back = `${HOME}/api/auth/callback/discord?code=once&state=${there.searchParams.get("state")}`;
  return auth.handler(new Request(back, { headers: { cookie: [cookie, cookiesOf(begin)].filter(Boolean).join("; ") } }));
}

test("somebody signs in with Discord, comes back, and deletes the account", async () => {
  discordSays({ id: "80351110224678912", username: "nelly", global_name: "Nelly" });
  const done = await withDiscord();
  expect(done.headers.get("location")).toBe("/build-editor");
  const me = await who(cookiesOf(done));
  expect(me).toEqual({ id: expect.any(String), name: "Nelly", email: null, isAdmin: false });

  // Nothing of what is not needed is in the database
  const all = JSON.stringify(await Promise.all([account, session, user, verification].map((it) => store.select().from(it))));
  for (const secret of ["key to Discord", "another key", "cdn.discordapp.com"]) expect(all).not.toContain(secret);
  const [row] = await store.select().from(session);
  expect([row!.ipAddress, row!.userAgent]).toEqual([null, null]);

  await withDiscord();
  expect(await store.select().from(user)).toHaveLength(1);

  await store.insert(kept).values({ userId: me!.id, kind: "team", key: "A", value: {}, version: 1 });
  await forget(store, me!.id);
  expect(await who(cookiesOf(done))).toBeNull();
  for (const it of [account, session, user, kept]) expect(await store.select().from(it)).toEqual([]);
});

test("a sign-in that did not begin in this browser is refused", async () => {
  discordSays({ id: "3", username: "three", global_name: null });
  const answer = await auth.handler(new Request(`${HOME}/api/auth/callback/discord?code=once&state=made-up`));
  expect(answer.headers.get("location")).toContain("error");
  expect(await store.select().from(user)).toEqual([]);
});

test("somebody signs up with an email and a password, and nobody gets in with another one", async () => {
  const made = await ask("/sign-up/email", { email: "Ann@mail.example", password: PASSWORD, name: "  Ann\n the   Monk " });
  expect(await who(cookiesOf(made))).toMatchObject({ name: "Ann the Monk", email: "ann@mail.example", isAdmin: false });
  const again = await ask("/sign-in/email", { email: "ann@mail.example", password: PASSWORD });
  expect(await who(cookiesOf(again))).toMatchObject({ name: "Ann the Monk" });
  expect((await ask("/sign-in/email", { email: "ann@mail.example", password: `${PASSWORD}?` })).status).toBe(401);
  expect((await ask("/sign-up/email", { email: "bob@mail.example", password: "short", name: "Bob" })).status).toBe(400);
  expect(JSON.stringify(await store.select().from(account))).not.toContain(PASSWORD);
});

test("nobody makes themselves an admin", async () => {
  const eves = { email: "eve@mail.example", password: PASSWORD, name: "Eve" };
  expect((await ask("/sign-up/email", { ...eves, role: "admin" })).ok).toBe(false);
  const eve = cookiesOf(await ask("/sign-up/email", eves));
  await ask("/update-user", { role: "admin" }, { cookie: eve });
  const me = await who(eve);
  expect(me).toMatchObject({ name: "Eve", isAdmin: false });
  expect((await ask("/admin/set-role", { userId: me!.id, role: "admin" }, { cookie: eve })).status).toBe(403);
});

test("Discord can be added to an account with an email, and then leads to the same one", async () => {
  const ann = cookiesOf(await ask("/sign-in/email", { email: "ann@mail.example", password: PASSWORD }));
  discordSays({ id: "77", username: "ann_at_discord", global_name: null });
  await withDiscord(ann);
  expect(await who(cookiesOf(await withDiscord()))).toEqual(await who(ann));
  expect(await who(ann)).toMatchObject({ email: "ann@mail.example" });
});

test("nobody can take the made-up address of somebody at Discord", async () => {
  const taken = await ask("/sign-up/email", { email: "123@discord.invalid", password: PASSWORD, name: "Thief" });
  expect(taken.ok).toBe(false);
  expect(await store.select().from(user).where(eq(user.name, "Thief"))).toEqual([]);
});

test("an admin gives somebody a link for a new password, and the old one ends everywhere", async () => {
  const before = cookiesOf(await ask("/sign-in/email", { email: "ann@mail.example", password: PASSWORD }));
  const link = new URL(await linkForPassword(auth, (await who(before))!.id, HOME));
  expect(link.origin + link.pathname).toBe(`${HOME}/account`);
  const token = link.searchParams.get("reset");
  expect((await ask("/reset-password", { token, newPassword: "another long one" })).status).toBe(200);
  expect(await who(before)).toBeNull();
  expect((await ask("/sign-in/email", { email: "ann@mail.example", password: PASSWORD })).status).toBe(401);
  expect((await ask("/sign-in/email", { email: "ann@mail.example", password: "another long one" })).status).toBe(200);
  expect((await ask("/reset-password", { token, newPassword: "once more, please" })).status).toBe(400);
});

test("with emails, an address counts once it is confirmed, and a forgotten password gets a link", async () => {
  const sent: Mail[] = [];
  const by = authFor(store, { ...KEYS, send: async (mail) => void sent.push(mail) });
  const linkIn = (mail: Mail | undefined) => new URL(/https:\S+/.exec(mail!.text)![0]);
  await ask("/sign-up/email", { email: "carl@mail.example", password: PASSWORD, name: "BUY THIS" }, { by });
  expect((await ask("/sign-in/email", { email: "carl@mail.example", password: PASSWORD }, { by })).status).toBe(403);
  expect(sent[0]).toMatchObject({ to: "carl@mail.example" });
  // Others could make this website send their advertisement
  expect(JSON.stringify(sent)).not.toContain("BUY THIS");
  const confirmed = await by.handler(new Request(linkIn(sent[0])));
  expect(await who(cookiesOf(confirmed))).toMatchObject({ email: "carl@mail.example" });

  sent.length = 0;
  await ask("/request-password-reset", { email: "carl@mail.example" }, { by });
  await vi.waitFor(() => expect(sent).toHaveLength(1));
  const token = linkIn(sent[0]).searchParams.get("reset");
  expect((await ask("/reset-password", { token, newPassword: "another long one" }, { by })).status).toBe(200);
});

test("a visitor costs no question to the database", async () => {
  const never = vi.fn(async () => auth);
  expect(await whoIs(never, new Headers({ cookie: "other=1" }))).toBeNull();
  expect(never).not.toHaveBeenCalled();
});

test("nobody can sign in without a secret, and Discord needs both of its keys", () => {
  const all = { DISCORD_CLIENT_ID: "a", DISCORD_CLIENT_SECRET: "b", AUTH_SECRET: "c" };
  expect(keysFrom(all)).toEqual({ discord: { id: "a", secret: "b" }, secret: "c", send: null });
  expect(keysFrom({ ...all, AUTH_SECRET: "" })).toBeNull();
  expect(keysFrom({ ...all, DISCORD_CLIENT_SECRET: "" })?.discord).toBeNull();
  expect(keysFrom({}, true)).not.toBeNull();
  expect(keysFrom({ ...all, SMTP_HOST: "mail.example", MAIL_FROM: "a@mail.example" })?.send).toBeTypeOf("function");
});
