// Pictures and descriptions of skills from the Guild Wars Wiki. What was loaded once stays in the folder `data`, which is not in
// the repository, in the same files as in the window: apps/bot/src/wiki.rs.

import { mkdir, readFile, rename, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { md5 } from "../src/md5.ts";

const PICTURES = "https://wiki.guildwars.com/images/";
/** Answers with the text of up to 50 pages. */
const PAGES =
  "https://wiki.guildwars.com/api.php?action=query&format=json&formatversion=2&redirects=1&prop=revisions&rvprop=content&rvslots=main&rvsection=0&titles=";
const MOST_PAGES = 50;
const LONGEST = 20_000;
/** So long the wiki is left alone after it could not be reached. */
const PAUSE = 60_000;

const encoded = (text: string) =>
  encodeURIComponent(text).replace(/[!'()*]/g, (it) => `%${it.charCodeAt(0).toString(16).toUpperCase()}`);

/** PvP, Luxon and Kurzick versions have the picture of the normal skill. */
export function pictureAddress(name: string): string {
  const file = `${name.replace(/ \((?:PvP|Luxon|Kurzick)\)$/, "").replaceAll(" ", "_")}.jpg`;
  const folder = md5(file).slice(0, 2);
  return `${PICTURES}${folder[0]}/${folder}/${encoded(file)}`;
}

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

/** Costs in the first line and then the description. Empty if the page has none. */
export function describe(page: string): string {
  const text = field(page, "description");
  if (!text) return "";
  const units: [string, string][] = [
    ["type", ""],
    ["energy", " energy"],
    ["adrenaline", " adrenaline"],
    ["upkeep", " upkeep"],
    ["sacrifice", " health sacrifice"],
    ["overcast", " overcast"],
    ["activation", "s cast"],
    ["recharge", "s recharge"],
  ];
  const costs = units.map(([name, unit]) => [field(page, name), unit]).filter(([value]) => value);
  return `${costs.map((it) => it.join("")).join(", ")}\n${text}`;
}

interface Answer {
  query?: {
    pages?: { title: string; revisions?: { slots?: { main?: { content?: string } } }[] }[];
    normalized?: { from: string; to: string }[];
    redirects?: { from: string; to: string }[];
  };
}

/** The text of each of these pages, by the name that was asked for. */
export function readPages(answer: Answer, names: string[]): Map<string, string> {
  const pages = new Map(answer.query?.pages?.map((it) => [it.title, it.revisions?.[0]?.slots?.main?.content ?? ""]));
  const moved = new Map([...(answer.query?.normalized ?? []), ...(answer.query?.redirects ?? [])].map((it) => [it.from, it.to]));
  const found = names.map((name): [string, string] => {
    // First written in another way, and then moved
    const once = moved.get(name) ?? name;
    return [name, pages.get(moved.get(once) ?? once) ?? ""];
  });
  return new Map(found);
}

/** Another program never sees half a file. */
async function keep(file: string, bytes: string | Uint8Array) {
  const part = `${file}.${process.pid}.part`;
  await writeFile(part, bytes);
  await rename(part, file);
}

export class Wiki {
  private readonly pictures: string;
  private readonly descriptions: string;
  private readonly loading = new Map<number, Promise<Uint8Array | null>>();
  private failedAt = -PAUSE;

  constructor(
    data: string,
    private readonly names: Record<number, string>,
    private readonly get: (address: string) => Promise<Response> = (address) =>
      fetch(address, { signal: AbortSignal.timeout(LONGEST) }),
  ) {
    this.pictures = join(data, "skill_icons");
    this.descriptions = join(data, "skill_descriptions");
  }

  private async ask(address: string): Promise<Response | null> {
    if (performance.now() - this.failedAt < PAUSE) return null;
    try {
      const answer = await this.get(address);
      if (answer.ok || answer.status === 404) return answer.ok ? answer : null;
      throw new Error(`the wiki answered with ${answer.status}`);
    } catch (error) {
      this.failedAt = performance.now();
      console.warn(`Pictures and descriptions of skills cannot be loaded now: ${String(error)}`);
      return null;
    }
  }

  /** A JPEG, or `null` if there is none. */
  picture(id: number): Promise<Uint8Array | null> {
    const loading = this.loading.get(id) ?? this.load(id).finally(() => this.loading.delete(id));
    this.loading.set(id, loading);
    return loading;
  }

  private async load(id: number): Promise<Uint8Array | null> {
    const name = this.names[id];
    if (name === undefined) return null;
    const file = join(this.pictures, `${id}.jpg`);
    const known = await readFile(file).catch(() => null);
    if (known) return known;
    const answer = await this.ask(pictureAddress(name));
    const bytes = answer && new Uint8Array(await answer.arrayBuffer());
    // An error page is no picture. A JPEG begins with FF D8
    if (!bytes || bytes[0] !== 0xff || bytes[1] !== 0xd8) return null;
    await mkdir(this.pictures, { recursive: true });
    await keep(file, bytes);
    return bytes;
  }

  /** By the numbers of the skills. Those that could not be loaded are missing. */
  async describe(ids: number[]): Promise<Record<number, string>> {
    const texts: Record<number, string> = {};
    const missing: number[] = [];
    const fileOf = (id: number) => join(this.descriptions, `${id}.txt`);
    const read = ids.map(async (id) => {
      if (this.names[id] === undefined) return;
      const known = await readFile(fileOf(id), "utf8").catch(() => null);
      if (known === null) missing.push(id);
      else texts[id] = known;
    });
    await Promise.all(read);
    for (let at = 0; at < missing.length; at += MOST_PAGES) {
      const own = missing.slice(at, at + MOST_PAGES);
      const names = own.map((id) => this.names[id]!);
      const answer = await this.ask(PAGES + names.map(encoded).join("%7C"));
      const json = (await answer?.json().catch(() => null)) as Answer | null | undefined;
      if (!json?.query?.pages) break;
      const pages = readPages(json, names);
      await mkdir(this.descriptions, { recursive: true });
      for (const id of own) {
        texts[id] = describe(pages.get(this.names[id]!) ?? "");
        await keep(fileOf(id), texts[id]!);
      }
    }
    return texts;
  }
}
