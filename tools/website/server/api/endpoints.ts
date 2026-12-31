// The parts of the public API: what each one is called, what one can ask, and where the answer is from. Everything is made of the same
// files as the pages of the database. Nothing here knows anything about users.

import { z } from "zod";
import type { Facts, Skill } from "../../src/build-editor/facts.ts";
import type { Board, Place, PlaceRow } from "../../src/leaderboard/leaderboard.ts";
import { FIELDS, SIZES, type Overall, type OverallBoard } from "../../src/leaderboard/overall.ts";
import { linkToBest, nameOfPlace, slugOfPlace } from "../../src/leaderboard/words.ts";
import { slugOf, type Files, type Floor, type FoeOf, type Group, type MapOf, type NpcOf, type Outline, type PetOf, type PlaceOf, type QuestOf } from "../../src/site/data.ts";
import { fileAddress, itemAddress, pictureAddress } from "../../src/site/wiki.ts";
import * as shapes from "./shapes.ts";

/** Where everything is read. */
export interface Sources {
  file: <K extends keyof Files>(name: K) => Promise<Files[K]>;
  /** Of one map, such as `outlines-239`. */
  part: <T>(name: string) => Promise<T | null>;
  facts: () => Promise<Facts>;
  /** `null` while there is no database. */
  places: () => Promise<PlaceRow[] | null>;
  board: (place: Place) => Promise<Board | null>;
  overall: (which: Overall) => Promise<OverallBoard>;
}

/** What the answer to one request is made with. */
export interface Asked {
  from: Sources;
  /** The address of this website, for links. */
  origin: string;
}

/** Whoever asks for something that is not there. The text tells them. */
export class NotThere extends Error {}

export interface Endpoint {
  /** With `{…}` for what one fills in. */
  path: string;
  group: "Maps" | "Foes" | "Items" | "NPCs" | "Pets" | "Quests" | "Skills" | "Leaderboards";
  what: string;
  /** What `{…}` is. */
  about?: string;
  query: z.ZodObject;
  shape: z.ZodType;
  /** A list is given in parts, and `answer` returns all of it. */
  isList: boolean;
  /** Something that is there. */
  example: string;
  answer: (asked: Asked, key: string, query: never) => Promise<unknown>;
}

const MOST = 1_000;
const paging = { offset: z.coerce.number().int().min(0).default(0).describe("How many to leave out"), limit: z.coerce.number().int().min(1).max(MOST).default(100).describe("How many at once") };

type Row<T> = T extends z.ZodType ? z.infer<T> : never;

function list<S extends z.ZodType, Q extends z.ZodRawShape>(it: Pick<Endpoint, "path" | "group" | "what" | "example" | "about"> & { query: Q; shape: S; answer: (asked: Asked, key: string, query: z.infer<z.ZodObject<Q>>) => Promise<Row<S>[]> }): Endpoint {
  return { ...it, query: z.strictObject({ ...it.query, ...paging }), shape: shapes.listed(it.shape), isList: true };
}
function one<S extends z.ZodType, Q extends z.ZodRawShape = Record<never, never>>(it: Pick<Endpoint, "path" | "group" | "what" | "example" | "about"> & { query?: Q; shape: S; answer: (asked: Asked, key: string, query: z.infer<z.ZodObject<Q>>) => Promise<Row<S>> }): Endpoint {
  return { ...it, query: z.strictObject(it.query ?? {}), isList: false } as Endpoint;
}

// What one can ask

const q = z.string().max(100).optional().describe("Words that are in the name");
const word = (what: string) => z.string().max(100).optional().describe(what);
const yes = (what: string) => z.stringbool().optional().describe(what);
const mode = z.enum(["normal", "hard"]).optional().describe("Without it, both");
const MAP = "The number of a map, or its slug";

/** "Eye of the North" and "eye-of-the-north" are the same. What is not asked for always fits. */
const same = (value: string | null | undefined, wanted: string | undefined) => wanted === undefined || (typeof value === "string" && slugOf(value) === slugOf(wanted));
const is = (value: boolean, wanted: boolean | undefined) => wanted === undefined || value === wanted;
function has(name: string, wanted: string | undefined): boolean {
  const own = slugOf(name);
  return (wanted ?? "").split(/\s+/).every((it) => own.includes(slugOf(it)));
}

function found<T extends { slug: string; name: string }>(all: readonly T[], key: string, what: string): T {
  const wanted = slugOf(key);
  const it = all.find((it) => it.slug === wanted);
  if (!it) throw new NotThere(`There is no ${what} "${key}".`);
  return it;
}
function mapIn(maps: readonly MapOf[], key: string): MapOf {
  return /^\d+$/.test(key) ? (maps.find((it) => it.id === Number(key)) ?? found([], key, "map")) : found(maps, key, "map");
}

// What is said of it

const levelsOf = (it: FoeOf) => it.levels.map(([normal, hard]) => ({ normal, hard }));
/** Pictures belong to the game, so there are none on this server: whoever wants one loads it from the wiki. */
const inWiki = (picture: string | null) => picture && fileAddress(picture);
const modeOf = (hard: 0 | 1): "normal" | "hard" => (hard ? "hard" : "normal");

const mapRow = ({ origin }: Asked, it: MapOf): z.infer<typeof shapes.mapRow> => ({
  id: it.id,
  slug: it.slug,
  name: it.name,
  kind: it.what,
  region: it.region,
  campaign: it.campaign,
  foes: it.foes,
  hasGround: it.hasGround,
  page: `${origin}/map-viewer?map=${it.slug}`,
});
const foeRow = ({ origin }: Asked, it: FoeOf): z.infer<typeof shapes.foeRow> => ({
  slug: it.slug,
  name: it.name,
  profession: it.profession,
  secondary: it.secondary,
  creature: it.creature,
  boss: it.boss,
  levels: levelsOf(it),
  picture: inWiki(it.picture),
  page: `${origin}/foes/${it.slug}`,
});
const npcRow = ({ origin }: Asked, it: NpcOf): z.infer<typeof shapes.npcRow> => ({ slug: it.slug, name: it.name, kind: it.kind, profession: it.profession, picture: inWiki(it.picture), page: `${origin}/npcs/${it.slug}` });
const petOf = ({ origin }: Asked, places: readonly PlaceOf[], it: PetOf): z.infer<typeof shapes.pet> => ({
  ...it,
  places: it.places.map(([at, level]) => ({ ...places[at]!, level })),
  spots: it.spots.map(([map, level, x, y]) => ({ map, level, x, y })),
  picture: inWiki(it.picture),
  page: `${origin}/pets/${it.slug}`,
});
const questRow = ({ origin }: Asked, it: QuestOf): z.infer<typeof shapes.questRow> => ({ slug: it.slug, name: it.name, kind: it.kind, campaign: it.campaign, classes: it.classes, repeatable: it.isRepeatable, page: `${origin}/quests/${it.slug}` });
const skillRow = (it: Skill): z.infer<typeof shapes.skillRow> => ({
  id: it.id,
  slug: slugOf(it.name),
  name: it.name,
  profession: it.profession,
  attribute: it.attribute,
  type: it.type,
  elite: it.elite,
  pveOnly: it.pveOnly,
  picture: pictureAddress(it.name),
});
const boardRow = ({ origin }: Asked, maps: readonly MapOf[], missions: ReadonlySet<number>, it: PlaceRow): z.infer<typeof shapes.boardRow> => {
  const place = slugOfPlace(it, maps);
  return { place, name: it.farm ?? nameOfPlace(it, maps), map: it.map, mode: it.mode, kind: it.farm ? "farm" : "map", isMission: !it.farm && missions.has(it.map), runs: it.runs, teams: it.teams, page: `${origin}/leaderboard/${place}?mode=${it.mode}` };
};
const tenth = (value: number) => Math.round(value * 10) / 10;
/** What the members of a team have. Not who shares it or how it is called there: nothing about users is in here. */
const membersOf = (skills: readonly Skill[], members: Board["placed"][number]["members"]) => {
  const names = new Map(skills.map((it) => [it.id, it.name]));
  return members.map((it) => ({ profession: it.profession, secondary: it.secondary, skills: it.skills.filter((id) => id !== 0).map((id) => ({ id, name: names.get(id) ?? "" })) }));
};
const missionsIn = (facts: Facts) => new Set(facts.maps.filter((it) => it.isMission).map((it) => it.id));
async function placesIn({ from }: Asked): Promise<PlaceRow[]> {
  const all = await from.places();
  if (!all) throw new NotThere("There are no leaderboards at the moment.");
  return all;
}

export const ENDPOINTS: readonly Endpoint[] = [
  list({
    path: "/maps",
    group: "Maps",
    what: "All maps",
    query: { q, campaign: word("Such as `factions`"), region: word("Such as `kaineng-city`"), kind: word("`area`, `mission`, `mission-outpost`, `town` or `outpost`"), recorded: yes("Only maps whose foes were recorded, or only the others") },
    shape: shapes.mapRow,
    example: "/maps?campaign=factions&recorded=true",
    async answer(asked, _, query) {
      const { maps } = await asked.from.file("maps");
      return maps
        .filter((it) => has(it.name, query.q) && same(it.campaign, query.campaign) && same(it.region, query.region) && same(it.what, query.kind) && is(it.foes.normal + it.foes.hard > 0, query.recorded))
        .map((it) => mapRow(asked, it));
    },
  }),
  one({
    path: "/maps/{map}",
    group: "Maps",
    what: "One map, with its entrances and its foes",
    about: MAP,
    shape: shapes.map,
    example: "/maps/wajjun-bazaar",
    async answer(asked, key) {
      const [{ maps }, { foes }] = await Promise.all([asked.from.file("maps"), asked.from.file("foes")]);
      const map = mapIn(maps, key);
      const kinds = foes.flatMap(({ slug, name, boss, spots }) => {
        const here = spots.filter((it) => it[0] === map.id);
        const hard = here.filter((it) => it[1]).length;
        return here.length > 0 ? [{ slug, name, boss, normal: here.length - hard, hard }] : [];
      });
      return { ...mapRow(asked, map), entrances: (map.from ?? []).map(({ outpost, name, back: [x, y] }) => ({ outpost, name, x, y })), kinds };
    },
  }),
  one({
    path: "/maps/{map}/ground",
    group: "Maps",
    what: "The ground of a map: its outline, and where one can walk",
    about: MAP,
    shape: shapes.ground,
    example: "/maps/wajjun-bazaar/ground",
    async answer({ from }, key) {
      const map = mapIn((await from.file("maps")).maps, key);
      const [outline, squares] = await Promise.all([from.part<Outline>(`outlines-${map.id}`), from.part<Floor>(`floors-${map.id}`)]);
      if (!outline) throw new NotThere(`Nobody knows the ground of "${map.name}" yet.`);
      const { walked: _, ...own } = outline;
      return { map: map.id, outline: own, squares };
    },
  }),
  list({
    path: "/maps/{map}/foes",
    group: "Maps",
    what: "Each foe that was recorded on a map, and where it stands",
    about: MAP,
    query: { mode },
    shape: shapes.standing,
    example: "/maps/wajjun-bazaar/foes?mode=hard",
    async answer({ from }, key, { mode }) {
      const [{ maps }, { foes }] = await Promise.all([from.file("maps"), from.file("foes")]);
      const { id } = mapIn(maps, key);
      return foes.flatMap(({ slug, name, boss, spots }) =>
        spots.flatMap(([map, hard, level, x, y]) => (map === id && (mode ?? modeOf(hard)) === modeOf(hard) ? [{ slug, name, boss, mode: modeOf(hard), level, x, y }] : [])),
      );
    },
  }),
  list({
    path: "/maps/{map}/groups",
    group: "Maps",
    what: "Foes that stand together in hard mode",
    about: MAP,
    query: {},
    shape: shapes.group,
    example: "/maps/wajjun-bazaar/groups",
    async answer({ from }, key) {
      const map = mapIn((await from.file("maps")).maps, key);
      const round = (value: number, to: number) => Math.round(value * to) / to;
      const groups = (await from.part<Group[]>(`groups-${map.id}`)) ?? [];
      return groups.map((it) => ({ ...it, x: Math.round(it.x), y: Math.round(it.y), foes: it.foes.map((one) => ({ ...one, count: round(one.count, 100) })) }));
    },
  }),
  list({
    path: "/foes",
    group: "Foes",
    what: "All foes",
    query: {
      q,
      profession: word("Such as `ranger`"),
      creature: word("Such as `undead`"),
      boss: yes("Only bosses, or only the others"),
      map: word("The number or the slug of a map on which it was recorded"),
      skill: word("The slug of a skill that it uses"),
      drops: word("The slug of an item that it drops"),
    },
    shape: shapes.foeRow,
    example: "/foes?drops=plague-idol",
    async answer(asked, _, query) {
      const [{ foes, skills }, { maps }] = await Promise.all([asked.from.file("foes"), asked.from.file("maps")]);
      const map = query.map === undefined ? null : mapIn(maps, query.map);
      return foes
        .filter(
          (it) =>
            has(it.name, query.q) &&
            same(it.profession, query.profession) &&
            same(it.creature, query.creature) &&
            is(it.boss, query.boss) &&
            (!map || it.spots.some(([id]) => id === map.id)) &&
            (query.skill === undefined || it.skills.some(([at]) => same(skills[at]!.name, query.skill))) &&
            (query.drops === undefined || it.drops.some(([name]) => same(name, query.drops))),
        )
        .map((it) => foeRow(asked, it));
    },
  }),
  one({
    path: "/foes/{foe}",
    group: "Foes",
    what: "One foe, with its skills, armor, loot and places",
    about: "The slug of a foe",
    shape: shapes.foe,
    example: "/foes/am-fah-marksman",
    async answer(asked, key) {
      const { foes, skills, places } = await asked.from.file("foes");
      const it = found(foes, key, "foe");
      return {
        ...foeRow(asked, it),
        fleshy: it.fleshy,
        skills: it.skills.map(([at, onlyIf]) => {
          const { name, profession, elite, type } = skills[at]!;
          return { slug: slugOf(name), name, profession, elite, type, onlyIf: onlyIf ?? null };
        }),
        attributes: { normal: Object.fromEntries(it.ranks.normal), hard: Object.fromEntries(it.ranks.hard) },
        armor: Object.fromEntries(it.armor),
        armorLevel: it.armorLevel,
        weakTo: it.weak,
        resists: it.resists,
        health: it.health.map(([level, health]) => ({ level, health })),
        armies: it.armies,
        drops: it.drops.map(([name, onlyIf]) => ({ slug: slugOf(name), name, onlyIf: onlyIf ?? null })),
        places: it.places.map((at) => places[at]!),
        spots: it.spots.map(([map, hard, level, x, y]) => ({ map, mode: modeOf(hard), level, x, y })),
        spawns: it.about.map(({ map, x, y, hardOnly, seldom, when }) => ({ map, x, y, hardModeOnly: hardOnly, seldom, when })),
        note: it.note,
        source: it.source,
      };
    },
  }),
  list({
    path: "/items",
    group: "Items",
    what: "All items that foes drop, or that somebody takes for something",
    query: { q, kind: word("`unique`, `material` or `rare-material`") },
    shape: shapes.itemRow,
    example: "/items?kind=rare-material",
    async answer({ from, origin }, _, query) {
      const { items } = await from.file("items");
      return items.filter((it) => has(it.name, query.q) && same(it.kind, query.kind)).map(({ slug, name, kind, foes }) => ({ slug, name, kind, foes, picture: itemAddress(name), page: `${origin}/items/${slug}` }));
    },
  }),
  one({
    path: "/items/{item}",
    group: "Items",
    what: "One item: who drops it, and who takes it",
    about: "The slug of an item",
    shape: shapes.item,
    example: "/items/plague-idol",
    async answer({ from, origin }, key) {
      const [{ items }, { foes }, { npcs }] = await Promise.all([from.file("items"), from.file("foes"), from.file("npcs")]);
      const { slug, name, kind, foes: count, taken, source } = found(items, key, "item");
      return {
        slug,
        name,
        kind,
        foes: count,
        picture: itemAddress(name),
        page: `${origin}/items/${slug}`,
        droppedBy: foes.flatMap((it) => it.drops.flatMap(([item, onlyIf]) => (item === name ? [{ slug: it.slug, name: it.name, boss: it.boss, onlyIf: onlyIf ?? null }] : []))),
        takenBy: taken.map(([npc, things]) => ({ slug: npc, name: npcs.find((it) => it.slug === npc)?.name ?? npc, things })),
        source,
      };
    },
  }),
  list({
    path: "/npcs",
    group: "NPCs",
    what: "Everybody who is no foe: traders, collectors, henchmen and all others",
    query: { q, kind: word("Such as `collector`"), profession: word("Such as `monk`"), map: word("The number or the slug of a map") },
    shape: shapes.npcRow,
    example: "/npcs?kind=collector&map=wajjun-bazaar",
    async answer(asked, _, query) {
      const [{ npcs, places }, { maps }] = await Promise.all([asked.from.file("npcs"), asked.from.file("maps")]);
      const map = query.map === undefined ? null : mapIn(maps, query.map);
      return npcs
        .filter((it) => has(it.name, query.q) && same(it.kind, query.kind) && same(it.profession, query.profession) && (!map || it.places.some(([at]) => places[at]!.map === map.id) || it.spots.some(([id]) => id === map.id)))
        .map((it) => npcRow(asked, it));
    },
  }),
  one({
    path: "/npcs/{npc}",
    group: "NPCs",
    what: "One NPC, with its places, wares and quests",
    about: "The slug of an NPC",
    shape: shapes.npc,
    example: "/npcs/kegai",
    async answer(asked, key) {
      const { npcs, places } = await asked.from.file("npcs");
      const it = found(npcs, key, "NPC");
      return {
        ...npcRow(asked, it),
        services: it.services,
        places: it.places.map(([at, onlyIf]) => ({ ...places[at]!, onlyIf: onlyIf ?? null })),
        spots: it.spots.map(([map, x, y]) => ({ map, x, y })),
        wares: it.wares.map(({ costs, ...ware }) => ({ ...ware, costs: costs.map(([item, amount]) => ({ item, amount })) })),
        quests: it.quests.map(([name, gives, slug]) => ({ slug: slug ?? null, name, gives })),
        source: it.source,
      };
    },
  }),
  list({
    path: "/pets",
    group: "Pets",
    what: "All animals that a ranger can tame, with everything about them",
    query: { q, family: word("Such as `cat`") },
    shape: shapes.pet,
    example: "/pets?family=cat",
    async answer(asked, _, query) {
      const { pets, places } = await asked.from.file("pets");
      return pets.filter((it) => has(it.name, query.q) && same(it.family, query.family)).map((it) => petOf(asked, places, it));
    },
  }),
  one({
    path: "/pets/{pet}",
    group: "Pets",
    what: "One animal",
    about: "The slug of an animal",
    shape: shapes.pet,
    example: "/pets/black-widow",
    async answer(asked, key) {
      const { pets, places } = await asked.from.file("pets");
      return petOf(asked, places, found(pets, key, "pet"));
    },
  }),
  list({
    path: "/quests",
    group: "Quests",
    what: "All quests and missions",
    query: { q, kind: word("`main`, `side`, `mission` or `festival`"), campaign: word("Such as `factions`"), profession: word("Only those for this class, such as `monk`"), reward: word("The slug of a skill or an item that one gets for it") },
    shape: shapes.questRow,
    example: "/quests?kind=main&campaign=factions",
    async answer(asked, _, query) {
      const { quests } = await asked.from.file("quests");
      return quests
        .filter(
          (it) =>
            has(it.name, query.q) &&
            same(it.kind, query.kind) &&
            same(it.campaign, query.campaign) &&
            (query.profession === undefined || it.classes.some((one) => same(one, query.profession))) &&
            (query.reward === undefined || it.rewards.some(([what]) => same(what, query.reward))),
        )
        .map((it) => questRow(asked, it));
    },
  }),
  one({
    path: "/quests/{quest}",
    group: "Quests",
    what: "One quest or mission: what to do, what one gets, and what comes next",
    about: "The slug of a quest",
    shape: shapes.quest,
    example: "/quests/track-down-panaku",
    async answer(asked, key) {
      const [{ quests, places }, { npcs }] = await Promise.all([asked.from.file("quests"), asked.from.file("npcs")]);
      const it = found(quests, key, "quest");
      return {
        ...questRow(asked, it),
        story: it.story,
        alone: it.isAlone,
        difficult: it.isMaster,
        needs: it.needs,
        before: it.before,
        after: it.after,
        steps: it.steps,
        rewards: it.rewards.map(([what, amount, onlyIf]) => ({ what, amount, onlyIf: onlyIf ?? null })),
        place: it.place === null ? null : places[it.place]!,
        npcs: it.npcs.map(([slug, gives]) => ({ slug, name: npcs.find((one) => one.slug === slug)?.name ?? slug, gives })),
        source: it.source,
      };
    },
  }),
  list({
    path: "/skills",
    group: "Skills",
    what: "All skills that players can use outside of PvP",
    query: { q, profession: word("Such as `mesmer`"), attribute: word("Such as `domination-magic`"), type: word("Such as `hex-spell`"), elite: yes("Only elite skills, or only the others") },
    shape: shapes.skillRow,
    example: "/skills?profession=ritualist&elite=true",
    async answer({ from }, _, query) {
      const { skills } = await from.facts();
      return skills
        .filter((it) => has(it.name, query.q) && same(it.profession, query.profession) && same(it.attribute, query.attribute) && same(it.type, query.type) && is(it.elite, query.elite))
        .map(skillRow);
    },
  }),
  one({
    path: "/skills/{skill}",
    group: "Skills",
    what: "One skill: what it costs, what it does, and which foes use it",
    about: "The number of a skill, or its slug",
    shape: shapes.skill,
    example: "/skills/signet-of-spirits",
    async answer({ from }, key) {
      const [{ skills }, { foes, skills: used }] = await Promise.all([from.facts(), from.file("foes")]);
      const it = skills.find((it) => (/^\d+$/.test(key) ? it.id === Number(key) : slugOf(it.name) === slugOf(key)));
      if (!it) throw new NotThere(`There is no skill "${key}".`);
      const { energy, adrenaline, sacrifice, upkeep, overcast, activation, recharge, effects } = it;
      const at = used.findIndex((one) => one.name === it.name);
      const usedBy = foes.filter((foe) => foe.skills.some(([one]) => one === at)).map(({ slug, name, boss }) => ({ slug, name, boss }));
      return { ...skillRow(it), energy, adrenaline, sacrifice, upkeep, overcast, activation, recharge, effects: effects.map((one) => ({ ...one, attribute: one.attribute ?? it.attribute })), usedBy };
    },
  }),
  list({
    path: "/leaderboards",
    group: "Leaderboards",
    what: "All places that can be simulated",
    query: { mode },
    shape: shapes.boardRow,
    example: "/leaderboards?mode=hard",
    async answer(asked, _, { mode }) {
      const [all, { maps }, facts] = await Promise.all([placesIn(asked), asked.from.file("maps"), asked.from.facts()]);
      const missions = missionsIn(facts);
      return all.filter((it) => !mode || it.mode === mode).map((it) => boardRow(asked, maps, missions, it));
    },
  }),
  one({
    path: "/leaderboards/{place}",
    group: "Leaderboards",
    what: "The best teams of one place in our simulation, which is not the game itself",
    about: "The slug of a place",
    query: { mode: z.enum(["normal", "hard"]).default("hard").describe("Which mode") },
    shape: shapes.board,
    example: "/leaderboards/wajjun-bazaar?mode=hard",
    async answer(asked, key, { mode }) {
      const [all, { maps }, facts] = await Promise.all([placesIn(asked), asked.from.file("maps"), asked.from.facts()]);
      const { skills } = facts;
      const place = all.find((it) => it.mode === mode && slugOfPlace(it, maps) === slugOf(key));
      const board = place && (await asked.from.board({ map: place.map, farm: place.farm, mode: place.mode }));
      if (!board) throw new NotThere(`"${key}" cannot be simulated in ${mode} mode.`);
      const best = board.placed.map(({ members, isHelped, result, isEarlier }, at) => ({
        rank: at + 1,
        members: membersOf(skills, members),
        withConsumables: isHelped,
        runs: result.runs,
        cleared: result.cleared,
        seconds: result.seconds || null,
        deaths: result.deaths,
        earlierVersion: isEarlier,
      }));
      return { ...boardRow(asked, maps, missionsIn(facts), place), best };
    },
  }),
  list({
    path: "/best-teams",
    group: "Leaderboards",
    what: "The best teams overall in our simulation, on all maps or in all missions",
    query: {
      on: z.enum(FIELDS).default("maps").describe("What they are compared on"),
      size: z.enum(SIZES.map(String)).default("8").describe("How many people a team has"),
      mode: z.enum(["normal", "hard"]).default("hard").describe("Which mode"),
    },
    shape: shapes.bestTeam,
    example: "/best-teams?size=4",
    async answer({ from, origin }, _, { on: field, size, mode }) {
      const which: Overall = { on: field, size: SIZES.find((it) => `${it}` === size) ?? SIZES[0], mode };
      const [{ ranked }, { maps }, { skills }] = await Promise.all([from.overall(which), from.file("maps"), from.facts()]);
      return ranked.map(({ id, points, members, isHelped, result, on }, at) => ({
        rank: at + 1,
        points: tenth(points),
        members: membersOf(skills, members),
        withConsumables: isHelped,
        runs: result.runs,
        cleared: result.cleared,
        seconds: result.seconds && tenth(result.seconds),
        deaths: tenth(result.deaths),
        maps: on.map((it) => ({ map: slugOfPlace({ map: it.map, farm: null }, maps), points: tenth(it.points), runs: it.result.runs, cleared: it.result.cleared, seconds: it.result.seconds && tenth(it.result.seconds), deaths: tenth(it.result.deaths) })),
        page: `${origin}${linkToBest(which, id)}`,
      }));
    },
  }),
];
