// Pictures, costs and descriptions of skills. They belong to the game and to the Guild Wars Wiki, so nothing here has a copy of them: the
// browser of whoever looks at the page loads them from the wiki, and never through the server of the page. Searching, sorting and the
// simulation go by the numbers in world/world.db.

import { md5 } from "./md5.ts";

const PICTURES = "https://wiki.guildwars.com/images/";
/** Answers with the text of up to 50 pages. With `origin=*` pages of others may read it: https://www.mediawiki.org/wiki/API:Cross-site_requests */
const PAGES =
  "https://wiki.guildwars.com/api.php?action=query&format=json&formatversion=2&redirects=1&prop=revisions&rvprop=content&rvslots=main&rvsection=0&origin=*&titles=";
const MOST_PAGES = 50;
/** Milliseconds in which the skills are gathered that are asked for together. */
const GATHERED = 60;
/** So long the wiki is left alone after it could not be reached. */
const PAUSE = 60_000;

const encoded = (text: string) =>
  encodeURIComponent(text).replace(/[!'()*]/g, (it) => `%${it.charCodeAt(0).toString(16).toUpperCase()}`);

/** Where the wiki has a file, such as `Am Fah Ranger.jpg`. */
export function fileAddress(name: string): string {
  const file = name.replaceAll(" ", "_");
  const folder = md5(file).slice(0, 2);
  return `${PICTURES}${folder[0]}/${folder}/${encoded(file)}`;
}

/** The picture of a skill. PvP, Luxon and Kurzick versions have that of the normal one. */
export const pictureAddress = (name: string) => fileAddress(`${name.replace(/ \((?:PvP|Luxon|Kurzick)\)$/, "")}.jpg`);

/** The picture of an item is called like the item. */
export const itemAddress = (name: string) => fileAddress(`${name}.png`);

/** Replaces everything between these marks, the innermost first. A mark without its other half stays. */
function replaced(text: string, open: string, close: string, by: (inside: string) => string): string {
  let done = "";
  let left = text;
  for (let end = left.indexOf(close); end >= 0; end = left.indexOf(close)) {
    done += left.slice(0, end);
    left = left.slice(end + close.length);
    const start = done.lastIndexOf(open);
    if (start < 0) done += close;
    else done = done.slice(0, start) + by(done.slice(start + open.length));
  }
  return done + left;
}

/** Without the marks of the wiki. */
function plain(text: string): string {
  const own = replaced(text, "{{", "}}", (inside) => {
    const [first = "", ...rest] = inside.split("|");
    // Grows with the attribute
    if ((first === "gr" || first === "gr2") && rest.length > 1) return `${rest[0]}...${rest[1]}`;
    if (first.startsWith("sic")) return "";
    // {{1/4}} is a fraction
    return rest.length === 0 ? first : rest.join("|");
  });
  const links = replaced(own, "[[", "]]", (inside) => inside.slice(inside.indexOf("|") + 1));
  const words = replaced(links, "<", ">", () => "");
  return words.replaceAll("'''", "").replaceAll("''", "").replaceAll("&nbsp;", " ").split(/\s+/).filter(Boolean).join(" ");
}

/** A field of the box about the skill: `| energy = 5`. */
function field(page: string, name: string): string {
  for (const line of page.split("\n")) {
    const value = new RegExp(`^\\s*\\|\\s*${name}\\s*=\\s*(.*)$`).exec(line)?.[1]?.trim();
    if (value && !/^[|}]/.test(value)) return plain(value);
  }
  return "";
}

export const COSTS = ["upkeep", "sacrifice", "overcast", "adrenaline", "energy", "activation", "recharge"] as const;
export type Cost = (typeof COSTS)[number];

/** A skill as its page has it. */
export interface Described {
  /** Such as "Elite Stance". */
  kind: string;
  /** Only what it has, such as `{ energy: "5", activation: "1/4" }`. */
  costs: Partial<Record<Cost, string>>;
  words: string;
}

/** Nothing if this is no page of a skill. */
export function describe(page: string): Described | null {
  const type = field(page, "type");
  const words = field(page, "description");
  if (!type && !words) return null;
  const costs = COSTS.map((name) => [name, field(page, name).replace("%", "")]).filter(([, value]) => value && value !== "0");
  const isElite = /^y/i.test(field(page, "elite")) && !/^elite/i.test(type);
  const kind = isElite ? `Elite ${type}` : type;
  // Descriptions begin with it too: "Elite Stance. For 5...20 seconds, you ..."
  const isTwice = words.toLowerCase().startsWith(`${kind.toLowerCase()}. `);
  return { kind, costs: Object.fromEntries(costs), words: isTwice ? words.slice(kind.length + 2) : words };
}

interface Answer {
  query?: {
    pages?: { title: string; revisions?: { slots?: { main?: { content?: string } } }[] }[];
    normalized?: { from: string; to: string }[];
    redirects?: { from: string; to: string }[];
  };
}

/** The text of each of these pages, by the name that was asked for. */
function readPages(answer: Answer, names: string[]): Map<string, string> {
  const pages = new Map(answer.query?.pages?.map((it) => [it.title, it.revisions?.[0]?.slots?.main?.content ?? ""]));
  const moved = new Map([...(answer.query?.normalized ?? []), ...(answer.query?.redirects ?? [])].map((it) => [it.from, it.to]));
  const found = names.map((name): [string, string] => {
    // First written in another way, and then moved
    const once = moved.get(name) ?? name;
    return [name, pages.get(moved.get(once) ?? once) ?? ""];
  });
  return new Map(found);
}

/** A piece of a description: words, or a number that grows with the attribute. */
export type Piece = string | { low: number; high: number };

/** `5...17` are the values at the ranks 0 and 15, as in the game. */
export function piecesOf(description: string): Piece[] {
  const pieces: Piece[] = [];
  let next = 0;
  for (const found of description.matchAll(/(\d+(?:\.\d+)?)\.\.\.(\d+(?:\.\d+)?)/g)) {
    pieces.push(description.slice(next, found.index), { low: Number(found[1]), high: Number(found[2]) });
    next = found.index + found[0].length;
  }
  pieces.push(description.slice(next));
  return pieces.filter((it) => it !== "");
}

/** https://wiki.guildwars.com/wiki/Template:Gr: it grows evenly, and on above 15 */
export const atRank = ({ low, high }: { low: number; high: number }, rank: number) =>
  Math.round(low + ((high - low) * rank) / 15);

/** What the page of an item says, in short. */
export interface AboutItem {
  /** Such as `["Rarity", "Gold"]`. */
  facts: [name: string, value: string][];
  words: string;
}

/** Fields of the box of an item that say something by themselves, with our names for them. */
const ITEM_FIELDS = { type: "Kind", rarity: "Rarity", value: "Worth", damage: "Damage", requirement: "Needs", salvage: "Salvages to", rare: "Seldom salvages to" };
/** What is longer was meant for the page of the wiki only. */
const LONGEST_FACT = 90;

export function describeItem(page: string): AboutItem | null {
  const facts = Object.entries(ITEM_FIELDS).flatMap(([name, own]): [string, string][] => {
    const value = field(page, name);
    return value && value.length <= LONGEST_FACT ? [[own, value]] : [];
  });
  // Boxes and pictures stand before the words
  const words = replaced(page, "{{", "}}", (inside) => (inside.includes("\n") ? "" : `{{${inside}}}`.replaceAll("{{", "\u0001").replaceAll("}}", "\u0002")))
    .replaceAll("\u0001", "{{")
    .replaceAll("\u0002", "}}")
    .split("\n")
    .filter((line) => !/^\s*(?:\[\[(?:File|Image):|[|{}*#:;=!])/i.test(line))
    .map(plain)
    .find((line) => line.length > 20);
  return facts.length > 0 || words ? { facts, words: words ?? "" } : null;
}

const described = new Map<string, Promise<Described | null>>();
let waiting: { name: string; done: (page: string | null) => void }[] = [];
let failedAt = -Infinity;

/** The text at the top of a page. `null` if the wiki cannot be reached, and nothing if there is no such page. */
function askPage(name: string): Promise<string | null> {
  return new Promise((done) => {
    waiting.push({ name, done });
    if (waiting.length === 1) setTimeout(askForAll, GATHERED);
  });
}

/** What the wiki says about a skill. `null` if it has no page or cannot be reached. */
export function askWiki(name: string): Promise<Described | null> {
  const known = described.get(name);
  if (known) return known;
  const asked = askPage(name).then((page) => {
    // What could not be had can be asked for again
    if (page === null) described.delete(name);
    return page === null ? null : describe(page);
  });
  described.set(name, asked);
  return asked;
}

export const askItem = async (name: string): Promise<AboutItem | null> => describeItem((await askPage(name)) ?? "");

async function askForAll() {
  const all = waiting;
  waiting = [];
  for (let at = 0; at < all.length; at += MOST_PAGES) {
    const own = all.slice(at, at + MOST_PAGES);
    const pages = await load(own.map((it) => it.name));
    for (const { name, done } of own) done(pages && (pages.get(name) ?? ""));
  }
}

async function load(names: string[]): Promise<Map<string, string> | null> {
  if (Date.now() - failedAt < PAUSE) return null;
  try {
    const answer = await fetch(PAGES + names.map(encoded).join("%7C"));
    const json = (await answer.json()) as Answer | null;
    if (json?.query?.pages) return readPages(json, names);
  } catch {
    // The page then shows what the database knows
  }
  failedAt = Date.now();
  return null;
}
