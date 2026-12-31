// Where the skills, runes and insignias of a team are from, for the shopping list: src/shopping-list/sources.ts.

import { capturesOf, effortOf } from "../src/database/captures";
import { canCapture, foeRows } from "../src/database/model";
import type { Capture, FromQuest, Seller, Sources, Town } from "../src/shopping-list/sources";
import { slugOf, type Files, type MapOf, type NpcOf } from "../src/site/data";

/** Nobody can go back there: https://wiki.guildwars.com/wiki/Pre-Searing */
const BEFORE_SEARING = "Ascalon (pre-Searing)";

/** The game has these skills twice, once for each side: https://wiki.guildwars.com/wiki/Allegiance_rank. Our names of them are from server/facts.ts */
const SIDES: Record<string, string> = { "Kurzick Bureaucrat": "Kurzick", "Luxon Scavenger": "Luxon" };

/** What the wiki only says in words, and not in its lists. Each is from the page of the trainer or of the skill. */
const ALSO_TEACHES: Record<string, { likes?: string[]; skills?: string[] }> = {
  // "all non-elite core and Prophecies skills for all of the core professions": https://wiki.guildwars.com/wiki/Dakk
  // The skills are those that no list has. They are from Prophecies, because the trainers of the others have all of theirs
  Dakk: {
    likes: ["Sir Bertran", "Taltosh", "Captain Osric", "Marna", "Firstwatch Sergio", "Captain Greywind", "Ephaz", "Sorim", "Avena", "Master Scout Kiera", "Tengsao", "Bartoch", "Harnil", "Steig", "Gammel", "Thengen"],
    skills: ["Awaken the Blood", "Brutal Strike", "Deadly Riposte", "Fertile Season", "Kinetic Armor", "Shock", "Spinal Shivers", "Sympathetic Visage"],
  },
  // https://wiki.guildwars.com/wiki/Michiko and https://wiki.guildwars.com/wiki/Zendeht
  Michiko: { likes: ["Zhao Di", "Xu Fengxia", "Masaharu"] },
  Zendeht: { likes: ["Tohn", "Medando", "Baram", "Dau"] },
  // For a title: https://wiki.guildwars.com/wiki/Lightbringer_Signet, https://wiki.guildwars.com/wiki/Lightbringer%27s_Gaze and
  // https://wiki.guildwars.com/wiki/Sunspear_Rebirth_Signet
  "Seeker of Whispers": { skills: ["Lightbringer Signet", "Lightbringer's Gaze"] },
  Runduk: { skills: ["Sunspear Rebirth Signet"] },
};

/** Lion's Arch and Kaineng Center as they are during one quest: https://wiki.guildwars.com/wiki/Sunspears_in_Kryta */
const DURING_A_QUEST = /\(Sunspears in \w+\)$/;

const HARD_MODE = 1;

/** Everybody can go to a town. An outpost has to be found first, and an area has foes. */
function effortTo(what: MapOf["what"] | undefined, onlyIf: string | undefined): number {
  if (onlyIf || what === undefined) return 3;
  if (what === "town") return 0;
  return what === "area" ? 2 : 1;
}

/** `skills` are the slugs of those that players can have: quests also give gold and much else. */
export function sourcesFrom({ maps: { maps }, foes, npcs, quests }: Pick<Files, "maps" | "foes" | "npcs" | "quests">, skills: ReadonlySet<string>, prices: Sources["prices"]): Sources {
  const byId = new Map(maps.map((it) => [it.id, it]));
  const towns: Town[] = [];
  const townAt = new Map<string, number>();
  const sellers: Seller[] = [];

  /** Where somebody can be found, the easiest place first. */
  function placesOf({ places }: NpcOf): Town[] {
    const all = new Map<string, Town>();
    for (const [at, onlyIf] of places) {
      const { name, map: id, region } = npcs.places[at]!;
      const map = id === null ? undefined : byId.get(id);
      if (region === BEFORE_SEARING || DURING_A_QUEST.test(map?.name ?? name)) continue;
      const own = { name: map?.name ?? name, map: map?.slug ?? null, effort: effortTo(map?.what, onlyIf) };
      const known = all.get(own.name);
      if (!known || own.effort < known.effort) all.set(own.name, own);
    }
    return [...all.values()].sort((a, b) => a.effort - b.effort || a.name.localeCompare(b.name));
  }
  const numberOf = (town: Town): number => {
    const key = `${town.name} ${town.effort}`;
    const at = townAt.get(key) ?? towns.push(town) - 1;
    townAt.set(key, at);
    return at;
  };

  const listed = (npc: NpcOf | undefined) => npc?.wares.filter((it) => it.kind === "skill").map((it) => it.name) ?? [];
  const byName = new Map(npcs.npcs.map((it) => [it.name, it]));
  const taughtBy = (npc: NpcOf) => {
    const { likes = [], skills = [] } = ALSO_TEACHES[npc.name] ?? {};
    return new Set([...listed(npc), ...likes.flatMap((it) => listed(byName.get(it))), ...skills]);
  };
  const taught: Sources["taught"] = {};
  const runeTraders: number[] = [];
  for (const npc of npcs.npcs) {
    const teaches = taughtBy(npc);
    const isTrader = npc.services.includes("rune trader");
    if (teaches.size === 0 && !isTrader) continue;
    const own = placesOf(npc).map(numberOf);
    if (own.length === 0) continue;
    const at = sellers.push({ slug: npc.slug, name: npc.name, towns: own, forHeroPoints: npc.services.includes("hero skill trainer") }) - 1;
    if (isTrader) runeTraders.push(at);
    const side = SIDES[npc.name];
    for (const skill of teaches) (taught[slugOf(side ? `${skill} (${side})` : skill)] ??= []).push(at);
  }

  const people = new Map(npcs.npcs.map((it) => [it.slug, it]));
  const fromQuests: Sources["quests"] = {};
  for (const { slug, name, rewards, npcs: own } of quests.quests) {
    const given = rewards.map(([what]) => slugOf(what)).filter((it) => skills.has(it));
    if (given.length === 0) continue;
    const givers = own.flatMap(([it, gives]) => (gives ? (people.get(it) ?? []) : []));
    // Many who are there before the Searing are also somewhere after it, and the wiki does not say when they give a quest
    if (givers.some((it) => it.places.some(([at]) => npcs.places[at]!.region === BEFORE_SEARING))) continue;
    const [giver] = givers;
    const quest: FromQuest = { slug, name, from: giver?.name ?? null, at: (giver && placesOf(giver)[0]?.name) ?? null };
    for (const skill of new Set(given)) (fromQuests[skill] ??= []).push(quest);
  }

  const captures: Sources["captures"] = {};
  for (const row of foeRows(foes, byId, "hard").filter(canCapture)) {
    const all = capturesOf(row, byId, true).map((it): Capture => {
      const listed = row.foe.about.filter(({ map }) => map === it.map.id);
      const isHardOnly = listed.length > 0 && listed.every((it) => it.hardOnly) && row.foe.spots.every(([map, mode]) => map !== it.map.id || mode === HARD_MODE);
      const { id, slug, name, region } = it.map;
      return {
        name: row.foe.name,
        slug: row.foe.slug,
        map: { id, slug, name, region },
        words: isHardOnly ? `${it.words}, only in hard mode` : it.words,
        effort: effortOf(it) + Number(isHardOnly),
        isSure: it.when === "always" && it.at !== null,
      };
    });
    for (const { name } of row.elites) (captures[slugOf(name)] ??= []).push(...all);
  }
  for (const all of Object.values(captures)) all.sort((a, b) => Number(b.isSure) - Number(a.isSure) || a.effort - b.effort || a.map.name.localeCompare(b.map.name));

  return { towns, sellers, taught, quests: fromQuests, captures, runeTraders, prices };
}
