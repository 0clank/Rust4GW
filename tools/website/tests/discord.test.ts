import { generateKeyPairSync, sign } from "node:crypto";
import { resolve } from "node:path";
import { gunzipSync } from "node:zlib";
import { beforeAll, beforeEach, expect, test, vi } from "vitest";
import { answerDiscord, readKey } from "../server/discord/bot";
import { COMMANDS, type Given } from "../server/discord/commands";
import { channelFrom, postDay } from "../server/discord/daily";
import { register } from "../server/discord/register";
import { messageOf } from "../server/discord/today";
import { listed, plain, type Message } from "../server/discord/words";
import { knownFor } from "../server/known";
import type { Knows } from "../server/knows";
import { boardOf, collect, testedTeam } from "../server/leaderboard";
import { measuredFor, overallOf, standings } from "../server/overall";
import { preparedFiles } from "../server/prepared";
import { share } from "../server/shared";
import { openOwn, type Store } from "../server/store/open";
import { counted as days, tested, user } from "../server/store/tables";
import { todayOf } from "../server/today";
import { readTemplate } from "../src/build-editor/template";
import { loadMeasured, loadTeams } from "../src/measured/measured";
import type { Files } from "../src/site/data";
import { dayAfter } from "../src/today/rotation";
import { game, player, skill, team } from "./facts";

const HOME = "https://builds.example.com";
const files = preparedFiles(resolve(import.meta.dirname, "../../.."));
const { publicKey, privateKey } = generateKeyPairSync("ed25519");
/** As the page of an application at Discord shows it. */
const KEY = publicKey.export({ format: "der", type: "spki" }).subarray(-32).toString("hex");

let store: Store;
let knows: Knows;
let counted: string[];
beforeAll(async () => {
  store = await openOwn();
  const read = async (name: string) => JSON.parse(gunzipSync((await files(`${name}.json`))!.bytes).toString()) as unknown;
  const kept = new Map(await Promise.all((["maps", "foes", "quests"] as const).map(async (it) => [it as string, await read(it)] as const)));
  knows = {
    file: async <K extends keyof Files>(name: K) => kept.get(name) as Files[K],
    board: (place) => boardOf(store, "v1", place, new Map()),
    overall: async (which) => {
      const known = await knownFor(game);
      return overallOf(null, known, await standings([], known, "v1"), which);
    },
    game: async () => game,
    known: () => knownFor(game),
    measured: loadTeams,
    tested: async (id) => (await measuredFor(await knownFor(game))).teams.get(id)?.team ?? testedTeam(store, id),
  };
}, 120_000);
beforeEach(async () => {
  counted = [];
  await store.delete(tested);
  await store.delete(user);
});

/** Sends something as Discord does. */
async function send(content: unknown, { by = privateKey, body = JSON.stringify(content), time = "1798452000" } = {}) {
  const signature = sign(null, Buffer.from(time + JSON.stringify(content)), by).toString("hex");
  const request = new Request(`${HOME}/api/discord`, { method: "POST", headers: { "x-signature-ed25519": signature, "x-signature-timestamp": time }, body });
  return answerDiscord(request, readKey(KEY), knows, (what) => counted.push(what));
}
const optionsOf = (given: Given) => Object.entries(given).map(([name, value]) => ({ name, value }));
async function command(name: string, given: Given): Promise<Message & { allowed_mentions: unknown }> {
  const answer = await send({ type: 2, data: { name, options: optionsOf(given) } });
  expect(answer.status).toBe(200);
  const { type, data } = (await answer.json()) as { type: number; data: Message & { allowed_mentions: unknown } };
  expect(type).toBe(4);
  expect(data.allowed_mentions).toEqual({ parse: [] });
  return data;
}
async function suggest(name: string, option: string, text: string): Promise<{ name: string; value: string }[]> {
  const answer = (await (await send({ type: 4, data: { name, options: [{ name: option, value: text, focused: true }] } })).json()) as { type: number; data: { choices: { name: string; value: string }[] } };
  expect(answer.type).toBe(8);
  return answer.data.choices;
}

test("only Discord gets an answer", async () => {
  const ping = await send({ type: 1 });
  expect([ping.status, await ping.json()]).toEqual([200, { type: 1 }]);
  expect((await send({ type: 1 }, { by: generateKeyPairSync("ed25519").privateKey })).status).toBe(401);
  // Something else than what was signed
  expect((await send({ type: 1 }, { body: '{"type":2}' })).status).toBe(401);
  for (const headers of [{}, { "x-signature-ed25519": "zz", "x-signature-timestamp": "1" }, { "x-signature-ed25519": "0".repeat(128) }] as Record<string, string>[]) {
    const request = new Request(`${HOME}/api/discord`, { method: "POST", headers, body: '{"type":1}' });
    expect((await answerDiscord(request, readKey(KEY), knows, () => {})).status).toBe(401);
  }
  expect(() => readKey("not a key")).toThrow("DISCORD_PUBLIC_KEY");
});

// https://wiki.guildwars.com/wiki/Am_Fah_Marksman
test("/foe says what a foe does, drops and where it is", async () => {
  const { embeds, components } = await command("foe", { name: "am-fah-marksman" });
  const [it] = embeds!;
  expect(it).toMatchObject({ title: "Am Fah Marksman", url: `${HOME}/foes/am-fah-marksman`, description: "Ranger, level 20 (26 in hard mode), human" });
  const field = (name: string) => it!.fields!.find((one) => one.name === name)?.value;
  expect(field("Skills")).toMatch(/^\*\*Spike Trap\*\* \(elite\), /);
  expect(field("Drops")).toContain("Plague Idol");
  expect(field("How many we have seen")).toMatch(/Wajjun Bazaar \(\d\d\)/);
  // We have no pictures
  expect(it!.thumbnail!.url).toMatch(/^https:\/\/wiki\.guildwars\.com\/images\//);
  expect(components![0]!.components.map((one) => one.url)).toContain(`${HOME}/map-viewer?foe=am-fah-marksman`);
  expect(counted).toEqual(["foe"]);
});

test("a name does not have to be complete or chosen from the list", async () => {
  expect((await command("foe", { name: "Am Fah Marks" })).embeds![0]!.title).toBe("Am Fah Marksman");
  expect((await suggest("foe", "name", "am fah")).every((it) => it.name.startsWith("Am Fah"))).toBe(true);
  expect(await suggest("foe", "name", "marksman fah")).toEqual([{ name: "Am Fah Marksman", value: "am-fah-marksman" }]);
  expect(await suggest("foe", "name", "")).toHaveLength(25);
  expect((await suggest("team", "map", "wajjun"))[0]).toEqual({ name: "Wajjun Bazaar", value: "wajjun-bazaar" });
  const none = await command("foe", { name: "**Nobody** @everyone" });
  expect(none).toMatchObject({ flags: 64 });
  expect(none.content).toContain("\\*\\*Nobody\\*\\* \\@everyone");
});

test("/team has the best team of the leaderboard, with codes for the game, but not what people call it", async () => {
  await store.insert(user).values({ id: "ann", name: "Annabelle", email: "ann@mail.example" });
  const spirits = team([player("ritualist", { secondary: "necromancer", points: { "Channeling Magic": 12 }, skills: [skill("Painful Bond").id, skill("Signet of Spirits").id, 0, 0, 0, 0, 0, 0] })], { name: "Annabelles rude name", map: 239, mode: "hard" });
  await share(store, game, "ann", { kind: "team", content: spirits, note: "" });
  const runs = Array.from({ length: 6 }, (_, at) => ({ seed: 1 + at, isCleared: at > 0, seconds: 1_500, deaths: 1, left: 0 }));
  await collect(store, game, "v1", null, { version: "v1", map: 239, farm: null, mode: "hard", teams: [{ team: spirits, runs }] });
  const message = await command("team", { map: "wajjun-bazaar" });
  const [it] = message.embeds!;
  expect(it!.title).toBe("Wajjun Bazaar, hard mode");
  expect(it!.description).toContain("5 of 6 runs cleared, 25:00, 1.0 deaths in a run");
  expect(it!.description).toContain("You, Rt/N: **Signet of Spirits**");
  const code = readTemplate(/`(\S+)`/.exec(it!.description!)![1]!);
  expect(code.skills.slice(0, 2)).toEqual(spirits.members[0]!.skills.slice(0, 2));
  expect(message.components![0]!.components[0]!.url).toMatch(/\/leaderboard\/wajjun-bazaar\?mode=hard&team=\w+/);
  expect(JSON.stringify(message)).not.toMatch(/annabelle|rude/i);
});

test("before anybody has simulated, /team has what we have measured, and in normal mode it asks for help", async () => {
  const measured = (await loadMeasured("wajjun-bazaar"))!;
  const [it] = (await command("team", { map: "Wajjun Bazaar", mode: "hard" })).embeds!;
  expect(it!.description).toContain(`${measured.teams[0]!.cleared} of ${measured.teams[0]!.runs} runs cleared`);
  expect(it!.description!.match(/`\S+`/g)).toHaveLength(measured.teams[0]!.classes.length);
  expect(it!.fields![0]!.value.split("\n")).toHaveLength(2);
  const mission = (await loadTeams("imperial-sanctum", "normal"))!.teams[0]!;
  const [won] = (await command("team", { map: "Imperial Sanctum", mode: "normal" })).embeds!;
  expect(won!.description).toContain(`${mission.cleared} of ${mission.runs} runs won`);
  const none = await command("team", { map: "wajjun-bazaar", mode: "normal" });
  expect(none.content).toContain("Nobody has simulated");
  expect(none.components![0]!.components[0]!.url).toBe(`${HOME}/leaderboard/wajjun-bazaar?mode=normal`);
});

test("/best has the best teams overall, for as many people as one asks for", async () => {
  const [it] = (await command("best", { people: "4" })).embeds!;
  expect(it!.title).toBe("Best teams of 4, hard mode");
  expect(it!.description).toMatch(/^\*\*.+\*\*: \d+\.\d points, \d+ of \d+ runs cleared/);
  expect(it!.description!.match(/`\S+`/g)).toHaveLength(4);
  expect(it!.fields![0]!.value.split("\n")).toHaveLength(2);
  expect((await command("best", {})).embeds![0]!.description!.match(/`\S+`/g)).toHaveLength(8);
  const missions = (await command("best", { on: "missions" })).embeds![0]!;
  expect(missions).toMatchObject({ title: "Best teams of 8 for missions, hard mode", url: `${HOME}/leaderboard/missions?size=8&mode=hard` });
  const none = await command("best", { people: "6", mode: "normal" });
  expect(none.content).toContain("teams of 6 on maps in normal mode");
  expect(none.components![0]!.components[0]!.url).toBe(`${HOME}/leaderboard?size=6&mode=normal`);
});

test("/today has the quests that are there now, until when, and a team where we have one", async () => {
  vi.useFakeTimers({ now: Date.parse("2027-07-22T15:00:00Z"), toFake: ["Date"] });
  const [message] = await Promise.all([command("today", {})]).finally(() => vi.useRealTimers());
  const [it] = message!.embeds!;
  expect(it).toMatchObject({ url: `${HOME}/today?day=2027-07-21`, description: expect.stringContaining(`<t:${Date.parse("2027-07-22T16:00:00Z") / 1000}:R>`) });
  expect(it!.fields!.map((one) => one.name)).toEqual(["Mission", "Bounty", "Vanquish"]);
  const [mission, bounty, vanquish] = it!.fields!.map((one) => one.value);
  expect(mission).toMatch(/^\*\*\[Arborstone\]\(https:\/\/wiki\.guildwars\.com\/wiki\/Arborstone\)\*\*\nBest team here: \[.+\]\(.+\), \d+ of \d+ runs, \d+:\d\d$/);
  expect(bounty).toContain("in Frostmaw's Burrows, 5 levels\nElite skill: ");
  expect(vanquish).toMatch(/^\*\*\[Jaya Bluffs\]\(.*\)\*\*\nBest team here: \[.+\]\(https:\/\/builds\.example\.com\/team-finder\?map=jaya-bluffs&mode=hard\), \d+ of \d+ runs, \d+:\d\d$/);
});

test("a command that has gone, and one that fails, still get an answer", async () => {
  expect((await command("weather", {})).content).toContain("does not exist");
  knows = { ...knows, board: async () => Promise.reject(new Error("the database is away")) };
  expect(await command("team", { map: "wajjun-bazaar" })).toMatchObject({ content: expect.stringContaining("went wrong"), flags: 64 });
});

// https://docs.discord.com/developers/resources/message#embed-object-embed-limits
test("Discord takes the answer for each foe and each place", async () => {
  const wrong: string[] = [];
  const look = ({ embeds = [], content = "", components = [] }: Message, what: string) => {
    const texts = embeds.flatMap((it) => [it.title, it.description ?? "", it.footer?.text ?? "", ...(it.fields ?? []).flatMap((one) => [one.name, one.value])]);
    const isFine =
      content.length <= 2_000 &&
      texts.join("").length <= 6_000 &&
      embeds.every((it) => it.title.length <= 256 && (it.description ?? "x").length <= 4_096 && it.description !== "" && (it.fields ?? []).every((one) => one.value.length > 0 && one.value.length <= 1_024)) &&
      components.every((row) => row.components.length <= 5 && row.components.every((it) => it.url.length <= 512 && it.label.length <= 80));
    if (!isFine) wrong.push(what);
  };
  const [foe, best] = [COMMANDS.find((it) => it.about.name === "foe")!, COMMANDS.find((it) => it.about.name === "team")!];
  const quiet: Knows = { ...knows, board: async () => null };
  for (const { slug } of (await knows.file("foes")).foes) look(await foe.answer(quiet, { name: slug }, HOME), slug);
  const places = await best.suggest(quiet, "");
  expect(places.length).toBeGreaterThan(20);
  for (const { value } of places) look(await best.answer(quiet, { map: value }, HOME), value);
  const overall = COMMANDS.find((it) => it.about.name === "best")!;
  for (const people of ["8", "6", "4"]) look(await overall.answer(knows, { people }, HOME), `best ${people}`);
  // As many days as until the first of the three rotations begins again
  for (let at = 0; at < 136; at += 1) look(messageOf(await todayOf(quiet, dayAfter("2026-12-31", at)), HOME), `day ${at}`);
  expect(wrong).toEqual([]);
}, 60_000);

const WEBHOOK = "https://discord.com/api/webhooks/123/a-secret_one";
const EVENING = Date.parse("2026-12-31T16:00:05Z");

test("each day is written once into its channel, also after a new start and with two servers", async () => {
  await store.delete(days);
  const sent: { url: string; body: Message }[] = [];
  const ask = (async (url: string, init: RequestInit) => {
    sent.push({ url, body: JSON.parse(String(init.body)) as Message });
    return Response.json({ id: "1" });
  }) as typeof fetch;
  const post = (now: number) => postDay(store, { webhook: WEBHOOK, origin: HOME }, (day) => todayOf(knows, day), now, ask);
  await Promise.all([post(EVENING), post(EVENING)]);
  await post(EVENING + 23 * 3_600_000);
  expect(sent).toHaveLength(1);
  expect(sent[0]!.url).toBe(`${WEBHOOK}?wait=true&with_components=true`);
  expect(sent[0]!.body).toMatchObject({ allowed_mentions: { parse: [] }, embeds: [{ url: `${HOME}/today?day=2026-12-31` }] });
  await post(EVENING + 24 * 3_600_000);
  expect(sent.map((it) => it.body.embeds![0]!.url)).toEqual(["2026-12-31", "2027-01-01"].map((it) => `${HOME}/today?day=${it}`));
});

test("a day that Discord did not take is tried again, and the error does not have the address of the channel", async () => {
  await store.delete(days);
  const answers = [() => new Response("busy", { status: 503 }), () => Promise.reject(new Error("no network")), () => Response.json({ id: "1" })];
  let asked = 0;
  const ask = (async () => answers[asked++]!()) as typeof fetch;
  const post = () => postDay(store, { webhook: WEBHOOK, origin: HOME }, (day) => todayOf(knows, day), EVENING, ask);
  const refused = await post().catch(String);
  expect(refused).toContain("503 busy");
  expect(refused).not.toContain("a-secret_one");
  await expect(post()).rejects.toThrow("no network");
  await post();
  await post();
  expect(asked).toBe(3);
});

test("the channel of the day only takes the address of a webhook, and links without the port of Coolify", () => {
  const own = { SERVICE_URL_PAGES_8080: "https://builds.example.com:8080" };
  expect(channelFrom(own)).toBeNull();
  expect(channelFrom({ ...own, DISCORD_TODAY_WEBHOOK: `${WEBHOOK}\n` })).toEqual({ webhook: WEBHOOK, origin: HOME });
  for (const wrong of ["https://example.com/api/webhooks/1/a", "http://discord.com/api/webhooks/1/a", "https://discord.com/channels/1/2"]) {
    expect(() => channelFrom({ ...own, DISCORD_TODAY_WEBHOOK: wrong })).toThrow("DISCORD_TODAY_WEBHOOK");
  }
  expect(() => channelFrom({ DISCORD_TODAY_WEBHOOK: WEBHOOK })).toThrow("SERVICE_URL_PAGES_8080");
});

test("the commands are told to Discord with the values for signing in", async () => {
  const asked: { url: string; init: RequestInit }[] = [];
  const ask = (async (url: string, init: RequestInit) => {
    asked.push({ url, init });
    return Response.json(url.endsWith("/token") ? { access_token: "a token" } : []);
  }) as typeof fetch;
  await register({ id: "42", secret: "a secret" }, ask);
  expect(asked.map((it) => `${it.init.method} ${it.url}`)).toEqual(["POST https://discord.com/api/v10/oauth2/token", "PUT https://discord.com/api/v10/applications/42/commands"]);
  expect(asked[0]!.init.headers).toMatchObject({ authorization: `Basic ${btoa("42:a secret")}` });
  expect(String(asked[0]!.init.body)).toBe("grant_type=client_credentials&scope=applications.commands.update");
  expect(asked[1]!.init.headers).toMatchObject({ authorization: "Bearer a token" });
  const commands = JSON.parse(String(asked[1]!.init.body)) as { name: string; description: string; options: { name: string; description: string }[] }[];
  expect(commands.map((it) => it.name)).toEqual(["foe", "team", "best", "today"]);
  for (const it of commands.flatMap((it) => [it, ...it.options])) {
    expect(it.name).toMatch(/^[-_a-z0-9]{1,32}$/);
    expect(it.description.length).toBeLessThanOrEqual(100);
  }
  const refused = (async () => new Response('{"error":"invalid_client"}', { status: 401 })) as typeof fetch;
  await expect(register({ id: "42", secret: "wrong" }, refused)).rejects.toThrow(/401.*invalid_client/);
});

test("a long list ends with how many are left", () => {
  expect(listed(["a", "b"])).toBe("a, b");
  const long = listed(Array.from({ length: 100 }, (_, at) => `Skill ${at}`), 60);
  expect(long).toMatch(/^Skill 0, Skill 1.* and \d+ more$/);
  expect(long.length).toBeLessThanOrEqual(60);
  expect(plain("[a](b) _c_")).toBe("\\[a\\](b) \\_c\\_");
});
