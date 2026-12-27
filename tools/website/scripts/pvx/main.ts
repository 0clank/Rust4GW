// Makes src/build-editor/presets.json from an export of the PvX wiki. Only skills, attributes and gear are taken, and never its words.
//
//   npm run presets -- <the export>
//
// https://gwpvx.fandom.com answers programs with a check for people, so somebody has to open this in a browser and save it:
// https://gwpvx.fandom.com/api.php?action=query&generator=categorymembers&gcmtitle=Category:All_working_general_builds&gcmlimit=500&export=1&exportnowrap=1
//
// What it writes to the console could not be taken over, or was decided by it. Look through it after each run.

import { readFileSync, writeFileSync } from "node:fs";
import { readFacts } from "../../server/facts";
import type { Skill } from "../../src/build-editor/facts";
import { Game } from "../../src/build-editor/numbers";
import type { BuildPreset, Presets, TeamPreset, Wanted } from "../../src/build-editor/presets";
import { SLOTS } from "../../src/build-editor/team";
import { gearFrom, type Gear } from "./gear";
import { BY_HAND } from "./pages";
import { PETS, SETS } from "./sets";
import { TEAMS, type Part } from "./teams";
import { closest, letters, withoutMarkup } from "./words";

/** A bar with its attributes, and the text that belongs to it. */
interface Block {
  /** Where it is in the page, in letters and among the bars. */
  at: number;
  index: number;
  name: string | null;
  heading: string;
  /** "Me/any" */
  professions: string;
  attributes: string;
  skills: string[];
  /** Up to the next bar or section: skills for the places that are free. */
  after: string;
  /** Up to the next bar or the end of the section with all below it. */
  rest: string;
}

interface Page {
  title: string;
  text: string;
}

const home = process.cwd() + "/../..";
const game = new Game(await readFacts(home, "server"));
const notes: string[] = [];

function pagesOf(xml: string): Page[] {
  const plain = (text: string) =>
    text.replaceAll("&lt;", "<").replaceAll("&gt;", ">").replaceAll("&quot;", '"').replaceAll("&#039;", "'").replaceAll("&amp;", "&");
  return [...xml.matchAll(/<page>.*?<title>(.*?)<\/title>.*?<text[^>]*>(.*?)<\/text>/gs)].map(([, title, text]) => ({
    title: plain(title!),
    text: plain(text!).replace(/<!--.*?-->/gs, "").replace(/<pre>.*?<\/pre>/gs, ""),
  }));
}

const HEADING = /^(=+)\s*([^=\n].*?)\s*=+\s*$/gm;
const BAR = /\[build ([^\]]*)\](.*?)\[\/build\]/gis;

function blocksOf({ text }: Page): Block[] {
  const bars = [...text.matchAll(BAR)];
  return bars.map((bar, index) => {
    const end = bar.index + bar[0].length;
    const before = text.slice(0, bar.index);
    const [, level = "", heading = ""] = [...before.matchAll(HEADING)].at(-1) ?? [];
    const upToNext = text.slice(end, bars[index + 1]?.index ?? text.length);
    const following = [...upToNext.matchAll(HEADING)].find(([, marks]) => marks!.length <= level.length);
    const rest = upToNext.slice(0, following?.index);
    const named = /\{\{variantbar\|([^[]*)$/i.exec(before)?.[1];
    const professions = /prof=(\S+)/i.exec(bar[1]!)?.[1] ?? "";
    const section = upToNext.search(/^=+[^=\n].*=+\s*$/m);
    return {
      at: bar.index,
      index,
      name: /name=([^|]*)/.exec(named ?? "")?.[1]?.trim() ?? null,
      heading: withoutMarkup(heading),
      professions,
      attributes: bar[1]!.replace(/(name="[^"]*"|prof=\S+)/gi, ""),
      skills: [...bar[2]!.matchAll(/\[([^\]]+)\]/g)].map(([, name]) => name!),
      after: section < 0 ? upToNext : upToNext.slice(0, section),
      rest,
    };
  });
}

const PROFESSIONS: Record<string, string> = {
  a: "assassin", d: "dervish", e: "elementalist", me: "mesmer", mo: "monk", n: "necromancer", p: "paragon", r: "ranger", rt: "ritualist", w: "warrior",
};
/** Nothing for "any". */
function professionOf(word: string | undefined): string | null {
  const short = letters(word ?? "");
  if (!short || short === "any") return null;
  return PROFESSIONS[short] ?? Object.values(PROFESSIONS).find((it) => it.startsWith(short)) ?? null;
}

const isFree = (name: string) => letters(name).startsWith("optional");

/** The wiki also knows a skill by the first letters of its name. */
function skillOf(name: string): Skill | null {
  const known = game.facts.skills;
  const wanted = name.replace(/[@|].*$/, "").replace(/\((PvP|Kurzick|Luxon)\)/i, "");
  return closest(wanted, known, (it) => it.name.replace(/ \((Kurzick|Luxon)\)$/, ""));
}

interface Ranks {
  points: Record<string, number>;
  runes: Record<string, number>;
  headgear: string | null;
  /** Of professions that the character does not have: only a weapon can give them. */
  lent: string[];
}

function ranksOf(text: string, own: string[], where: string): Ranks {
  const ranks: Ranks = { points: {}, runes: {}, headgear: null, lent: [] };
  const all = game.facts.professions.flatMap((it) => it.attributes.map((attribute) => attribute.name));
  for (const [, word, sum] of text.replace(/smite/gi, "smiting").matchAll(/([A-Za-z][A-Za-z_ ]*?)\d?\s*=+\s*([\d+]+)/g)) {
    const [points, ...more] = sum!.split("+").map(Number);
    const name = closest(word!, own, (it) => it);
    if (!name) {
      const lent = closest(word!, all, (it) => it);
      if (lent) ranks.lent.push(lent);
      else notes.push(`${where}: no attribute ${word}`);
      continue;
    }
    if (points! > 0) ranks.points[name] = Math.min(points!, game.basics.costs.length - 1);
    // "12+1+3": the headgear, and a superior rune
    if (more.length > 1) ranks.headgear = name;
    const rune = more.length > 1 ? Math.max(...more) : more[0];
    if (rune) ranks.runes[name] = rune;
  }
  return ranks;
}

/** "Set Restoration Magic to 2", "Set the respective attribute to 2", "set Spawning Power to 10+3 and Smiting Prayers to 8". */
function withChanges(ranks: Ranks, text: string, skills: Skill[], own: string[]) {
  for (const line of text.split("\n")) {
    const about = skills.filter((it) => letters(line).includes(letters(it.name)));
    if (about.length === 0) continue;
    for (const [, name, sum] of line.matchAll(/(?:set|and|raise) (?:the )?([A-Za-z ]+?) (?:to|=) (\d+(?:\+\d)*)/gi)) {
      const attribute = /respective/i.test(name!) ? about.at(-1)!.attribute : closest(name!, own, (it) => it);
      const [points, rune] = sum!.split("+").map(Number);
      if (!attribute) continue;
      ranks.points[attribute] = points!;
      if (rune) ranks.runes[attribute] = rune;
    }
  }
}

const skillsIn = (text: string) =>
  [...text.matchAll(/\{\{skill (?:pvx)?icon\|([^|}]+)|\[\[([^\]|]+?)(?:@\d+)?\](?!\])/gi)].flatMap(([, icon, inText]) => {
    const name = icon ?? inText!;
    return isFree(name) ? [] : (skillOf(name) ?? []);
  });

interface More {
  /** Text about the gear, wherever it is. */
  gear: string;
  /** For the free places, chosen already. */
  skills?: string[];
  forHero?: boolean;
}

function wantedFrom(page: Page, block: Block, where: string, { gear: about, skills: given = [], forHero = false }: More): Wanted {
  const byHand = BY_HAND[page.title.replace("Build:", "")]?.[block.index];
  if (byHand?.skills) given = byHand.skills;
  const [first, second] = block.professions.split("/");
  const names = block.skills.slice(0, SLOTS);
  const chosen = given.map((it) => skillOf(it) ?? raise(`${where}: no skill ${it}`));
  const fixed = names.map((name) => {
    if (isFree(name)) return null;
    const skill = skillOf(name);
    if (!skill) notes.push(`${where}: no skill ${name}`);
    return skill;
  });
  const profession = professionOf(first) ?? "assassin";
  const foreign = [...fixed, ...chosen].find((it) => it?.profession && it.profession !== profession)?.profession;
  let secondary = professionOf(second) ?? foreign ?? null;
  if (secondary === profession) secondary = null;
  const ownOf = (other: string | null) =>
    [profession, ...(other ? [other] : [])].flatMap((it) =>
      game.profession(it).attributes.filter((attribute) => it === profession || !attribute.isPrimary).map((attribute) => attribute.name),
    );
  const ranks = ranksOf(`${block.attributes} ${byHand?.attributes ?? ""}`, ownOf(secondary), where);

  const free = names.flatMap((name, at) => (isFree(name) ? [at] : []));
  const bar: (Skill | null)[] = [...fixed];
  const has = (it: Skill) => bar.some((other) => other?.name === it.name);
  const put = (skill: Skill) => {
    const at = free.find((place) => bar[place] === null);
    if (at !== undefined) bar[at] = skill;
  };
  chosen.forEach(put);
  withChanges(ranks, withoutMarkup(block.after), chosen, ownOf(secondary));

  const near = skillsIn(block.after);
  const farther = near.length > 0 ? [] : skillsIn(page.text);
  const choices = [...new Set([...near, ...farther])].filter((it) => !has(it) && !(forHero && it.pveOnly));
  const mayHave = (it: Skill) =>
    !has(it) &&
    !(it.elite && bar.some((other) => other?.elite)) &&
    !(it.pveOnly && bar.filter((other) => other?.pveOnly).length >= 3) &&
    (!it.profession || it.profession === profession || it.profession === secondary);
  // Without ranks in its attribute a skill is hardly worth its place
  const isGood = (it: Skill) => it.pveOnly || !it.attribute || (ranks.points[it.attribute] ?? 0) > 0;
  for (const skill of choices) if (mayHave(skill) && isGood(skill)) put(skill);
  secondary ??= bar.find((it) => it?.profession && it.profession !== profession)?.profession ?? null;

  if (game.pointsUsed(ranks) > game.basics.attributePoints) {
    const before = JSON.stringify(ranks.points);
    const [lowest] = Object.entries(ranks.points).sort(([, a], [, b]) => a - b)[0]!;
    while (ranks.points[lowest]! > 0 && game.pointsUsed(ranks) > game.basics.attributePoints) ranks.points[lowest]!--;
    notes.push(`${where}: too many attribute points: ${before}, so ${lowest} has only ${ranks.points[lowest]}`);
  }
  const isOpen = free.map((at) => bar[at]?.name).filter((it) => it !== undefined);
  if (isOpen.length < free.length) notes.push(`${where}: ${free.length - isOpen.length} places stay free`);
  const skills: Record<string, number> = {};
  for (const it of bar) if (it?.attribute) skills[it.attribute] = (skills[it.attribute] ?? 0) + 1;
  const { gear, missing } = gearFrom(game, `${byHand?.gear ?? ""}\n${about}`, { profession, secondary, skills, ...ranks });
  for (const it of missing) notes.push(`${where}: ${it}`);
  const isChosen = isOpen.filter((name) => !chosen.some((it) => it.name === name));
  const title = page.title.replace("Build:", "");
  const pet = bar.some((it) => it?.needsPet) ? PETS[title] : undefined;
  return {
    profession,
    ...(secondary ? { secondary } : {}),
    skills: bar.map((it) => it?.name ?? ""),
    ...(isChosen.length > 0 ? { chosen: isChosen } : {}),
    points: ranks.points,
    ...gear,
    ...(forHero ? {} : withOtherSets(title, bar, ranks, gear)),
    ...(pet ? { pet } : {}),
  };
}

/** Those of the page, without the ones that are only for skills that this bar does not have. */
function withOtherSets(title: string, bar: (Skill | null)[], ranks: Ranks, { main, off }: Gear): Pick<Wanted, "main" | "off" | "others"> {
  const setsOf = SETS[title];
  if (!setsOf || !main) return {};
  const known = bar.filter((it) => it !== null);
  const has = (name: string) => known.some((it) => it.name === name);
  const ofShields = game.usualAttributesFor(game.weapons.get("shield")!);
  const [shield = "Tactics"] = ofShields.filter((it) => ranks.points[it]).sort((a, b) => ranks.points[b]! - ranks.points[a]!);
  const skillsOf = (attribute: string) => known.filter((it) => it.attribute === attribute).map((it) => it.name);
  const { first, others } = setsOf({ main, off, shield, has, skillsOf });
  const useful = others
    .map(({ skills = [], ...it }) => ({ ...it, skills: skills.filter(has) }))
    .filter((it) => it.uses.length > 0 || it.skills.length > 0)
    .map(({ skills, ...it }) => ({ ...it, ...(skills.length > 0 ? { skills } : {}) }));
  return { ...(first && { main: first.main, off: first.off }), ...(useful.length > 0 ? { others: useful } : {}) };
}

function raise(why: string): never {
  throw new Error(why);
}

/** Of a bar on the page of a team. Some have none of their own, and a link to the page of the build. */
function gearNear(block: Block): string {
  const link = /\[\[(Build:[^\]|]*)\|Build Page\]\]/.exec(block.after)?.[1];
  const linked = pages.find((it) => it.title === link);
  return `${block.rest}\n${linked ? gearOf(linked.text) : ""}`;
}

/** The sections about gear, wherever they are. */
function gearOf(text: string): string {
  const parts = text.split(/^(?==+[^=\n].*=+\s*$)/m);
  let depth = 0;
  return parts
    .filter((part) => {
      const [, marks, name] = /^(=+)\s*(.*?)\s*=+/.exec(part) ?? [];
      if (!marks) return false;
      if (/equip|armou?r|weapon/i.test(name!)) depth = marks.length;
      else if (marks.length <= depth) depth = 0;
      return depth > 0;
    })
    .map((part) => part.replace(/^=.*$/m, ""))
    .join("\n");
}

const TITLE = /^Build:((?:Any|[A-Z][a-z]?)\/(?:any|[A-Z][a-z]?)) (?:PvE )?(.*)$/;

function buildsFrom(page: Page): BuildPreset[] {
  const [, , title] = TITLE.exec(page.title) ?? raise(`What is ${page.title}?`);
  const about = gearOf(page.text);
  const blocks = blocksOf(page);
  if (blocks.length === 0) notes.push(`${page.title}: no build`);
  const isLeftOut = (block: Block) => BY_HAND[page.title.replace("Build:", "")]?.[block.index] === null;
  return blocks.filter((it) => !isLeftOut(it)).map((block) => {
    const own = block.name && withoutProfessions(block.name);
    const profession = title === "Self-KD" ? ` ${professionOf(block.professions.split("/")[0])}` : "";
    const name = own ?? `${title}${profession}`;
    return { name, page: page.title, build: wantedFrom(page, block, `${page.title} ${block.index} (${name})`, { gear: about }) };
  });
}

/** "N/Rt Blood is Power Healer" */
const withoutProfessions = (name: string) => name.replace(/^(?:Any|[A-Z][a-z]?)\/(?:any|[A-Z][a-z]?) /, "");

const OVERVIEW = /\{\{(?:mini skill bar|pvxsmall)\|([^}]*)\}\}/g;

function teamsFrom(page: Page, builds: BuildPreset[]): TeamPreset[] {
  const title = page.title.replace("Build:Team - ", "");
  const blocks = blocksOf(page);
  const bars = [...page.text.matchAll(OVERVIEW)].map((it) => ({
    at: it.index,
    skills: it[1]!.split("|").filter((name) => name && !/^\d+$/.test(name)),
  }));
  const used = new Map<Block, Wanted>();

  const memberOf = (part: Part, forHero: boolean): Wanted => {
    const wanted = typeof part === "number" ? { bar: part } : part;
    let block: Block;
    let given = wanted.skills;
    if ("build" in wanted) {
      block = blocks[wanted.build] ?? raise(`${title} has no build ${wanted.build}`);
    } else {
      const bar = bars[wanted.bar] ?? raise(`${title} has no bar ${wanted.bar}`);
      const inBar = bar.skills.filter((it) => !isFree(it)).map((it) => skillOf(it) ?? raise(`${title}: no skill ${it}`));
      // Those of the same tab stand between this overview and the next one
      const next = bars.find((it, at) => at > wanted.bar && blocks.some((other) => other.at > bar.at && other.at < it.at));
      const near = blocks.filter((it) => it.at > bar.at && (!next || it.at < next.at));
      const fixedOf = (it: Block) => it.skills.flatMap((name) => (isFree(name) ? [] : (skillOf(name) ?? [])));
      const alike = (it: Block) => fixedOf(it).filter((skill) => inBar.includes(skill)).length;
      block = near.reduce((best, it) => (alike(it) > alike(best) ? it : best));
      given ??= inBar.filter((it) => !fixedOf(block).includes(it)).map((it) => it.name);
      const free = block.skills.filter(isFree).length;
      if (alike(block) + Math.min(free, given.length) < inBar.length) notes.push(`${title}: bar ${wanted.bar} differs from its build: ${given.join(", ")}`);
    }
    const member = wantedFrom(page, block, `${title}, ${block.name ?? block.heading}`, { gear: gearNear(block), skills: given, forHero });
    if (!used.has(block)) used.set(block, member);
    return "hero" in wanted && wanted.hero ? { hero: wanted.hero, ...member } : member;
  };

  const setups = TEAMS[title] ?? raise(`Nobody has read ${page.title} yet`);
  const teams = setups.map(({ variant, player, heroes }) => ({
    name: title,
    ...(variant ? { variant } : {}),
    page: page.title,
    ...(player === undefined ? {} : { player: memberOf(player, false) }),
    heroes: heroes.map((it) => memberOf(it, true)),
  }));
  // Each of them is also good for one character, and those that no team has as well
  for (const block of blocks) {
    const name = nameOf(block);
    const forHero = !/player/i.test(block.name ?? block.heading);
    const build = used.get(block) ?? wantedFrom(page, block, `${title}, ${name}`, { gear: gearNear(block), forHero });
    builds.push({ name, page: page.title, build });
  }
  return teams;
}

/** With the elite skill, because the headings go by what somebody does in the team. */
function nameOf(block: Block): string {
  const name = withoutProfessions(block.name ?? block.heading)
    .replace(/^(hero |variable mesmer |player(?: build)? ?|for (?:melee|caster) players$)+/i, "")
    .replace(/ for fevered dreams players$| hero$| hero 2x$| \(\d.*\)$| x\d$| \d$/i, "")
    .replace(/Mesmers$/, "Mesmer");
  const elite = block.skills.flatMap((it) => (isFree(it) ? [] : (skillOf(it) ?? []))).find((it) => it.elite)?.name;
  if (!name) return elite ?? block.skills[0]!;
  return !elite || letters(name).includes(letters(elite)) ? name : `${name}, ${elite}`;
}

const file = process.argv[2] ?? raise("Which file has the export? npm run presets -- <file>");
const pages = pagesOf(readFileSync(file, "utf8"));
const isTeam = (it: Page) => it.title.startsWith("Build:Team");
const builds = pages.filter((it) => !isTeam(it)).flatMap(buildsFrom);
const single = builds.length;
const teams = pages.filter(isTeam).flatMap((it) => teamsFrom(it, builds));
const seen = new Set<string>();
const isNew = ({ build }: BuildPreset) => {
  const key = JSON.stringify([build.skills, build.points]);
  return !seen.has(key) && seen.add(key);
};
const presets: Presets = { builds: builds.filter(isNew), teams };
const lines = (all: object[]) => all.map((it) => JSON.stringify(it)).join(",\n");
writeFileSync("src/build-editor/presets.json", `{"builds":[\n${lines(presets.builds)}\n],"teams":[\n${lines(presets.teams)}\n]}\n`);
for (const title of [BY_HAND, TEAMS, SETS, PETS].flatMap(Object.keys)) {
  if (!pages.some((it) => it.title.endsWith(`:${title}`) || it.title.endsWith(` - ${title}`))) notes.push(`There is no page ${title}`);
}
for (const note of notes) console.log(note);
console.log(`${pages.length} pages: ${single} builds of single pages, ${presets.builds.length} with those of teams, ${teams.length} teams`);
