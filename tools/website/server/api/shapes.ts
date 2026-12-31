// What the public API answers. The documentation is made of this too, so each description is for people who have never seen this program.

import { z } from "zod";
import { QUEST_KINDS } from "../../src/site/data.ts";

const text = z.string();
const maybe = text.nullable();
const whole = z.number().int();
const slug = text.describe("Its name in addresses");
const profession = maybe.describe("Such as `ranger`");
const source = maybe.describe("The page of the Guild Wars Wiki that this is from");
const page = text.describe("Its page on this website");
const picture = maybe.describe("The address of its picture in the Guild Wars Wiki. We have no copy, so load it from there");
const onlyIf = maybe.describe("If it is not always so: when");
const mode = z.enum(["normal", "hard"]);
const x = z.number().describe("To the east, in the units of the game");
const y = z.number().describe("To the north, in the units of the game");

const named = z.strictObject({ slug, name: text });
const place = z.strictObject({ name: text, map: whole.nullable().describe("The number of the map, if it is known"), region: maybe, campaign: maybe });

export const mapRow = z.strictObject({
  id: whole.describe("The number that the game has for it"),
  slug,
  name: text,
  kind: z.enum(["area", "mission", "mission outpost", "town", "outpost", "guild hall", "arena"]).nullable(),
  region: maybe,
  campaign: maybe,
  foes: z.strictObject({ normal: whole, hard: whole }).describe("How many foes were recorded there"),
  hasGround: z.boolean(),
  page,
});
export const map = mapRow.extend({
  entrances: z.array(z.strictObject({ outpost: whole, name: text, x, y })).describe("Where one arrives from which outpost"),
  kinds: z.array(named.extend({ boss: z.boolean(), normal: whole, hard: whole })).describe("Its foes, and how many of each stand there"),
});
export const ground = z.strictObject({
  map: whole,
  outline: z
    .strictObject({ west: z.number(), south: z.number(), east: z.number(), north: z.number(), path: text.describe("The `d` of an SVG path, in the units of the game. North is up, so a picture has to be turned around") })
    .describe("Its edges, for a picture"),
  squares: z
    .strictObject({
      west: z.number(),
      south: z.number(),
      size: z.number().describe("The side of one square"),
      columns: whole,
      rows: whole,
      runs: z.array(whole).describe("Row by row from the south-west corner on: how many squares are no ground, then how many are, and so on"),
    })
    .nullable()
    .describe("Where one can walk"),
});
export const standing = named.extend({ boss: z.boolean(), mode, level: whole, x, y });
export const group = z.strictObject({
  number: whole,
  x,
  y,
  foes: z.array(z.strictObject({ name: text, boss: z.boolean(), count: z.number().describe("The mean of all visits") })),
});

export const foeRow = named.extend({ profession, secondary: maybe, creature: maybe.describe("Such as `Undead`"), boss: z.boolean(), levels: z.array(z.strictObject({ normal: whole, hard: whole.nullable() })), picture, page });
export const foe = foeRow.extend({
  fleshy: z.boolean().nullable().describe("Whether it can bleed, be poisoned or get a disease"),
  skills: z.array(named.extend({ profession, elite: z.boolean(), type: text, onlyIf })),
  attributes: z.strictObject({ normal: z.record(text, whole), hard: z.record(text, whole) }).describe("The ranks"),
  armor: z.record(text, whole).describe("Against each kind of damage"),
  armorLevel: whole.nullable().describe("The level that this armor is for, if it is not the first one"),
  weakTo: z.array(text),
  resists: z.array(text),
  health: z.array(z.strictObject({ level: whole, health: whole })).describe("In hard mode, from recordings"),
  armies: z.array(text),
  drops: z.array(named.extend({ onlyIf })),
  places: z.array(place).describe("Where the wiki has it"),
  spots: z.array(z.strictObject({ map: whole, mode, level: whole, x, y })).describe("Where it was recorded, which is only a part of all maps"),
  spawns: z
    .array(z.strictObject({ map: whole, x, y, hardModeOnly: z.boolean(), seldom: z.boolean(), when: z.array(text) }))
    .describe("Only of bosses: about where they are, from a list of players"),
  note: maybe,
  source,
});

export const itemRow = named.extend({ kind: z.enum(["unique", "material", "rare material"]).nullable(), foes: whole.describe("How many kinds of foes drop it"), picture: picture.describe("The address of its picture in the Guild Wars Wiki, if the wiki has one. We have no copy, so load it from there"), page });
export const item = itemRow.extend({
  droppedBy: z.array(named.extend({ boss: z.boolean(), onlyIf })),
  takenBy: z.array(named.extend({ things: whole.describe("How many different things one gets there for it") })).describe("Collectors and crafters"),
  source,
});

export const npcRow = named.extend({ kind: text.describe("What it is most of all"), profession, picture, page });
export const npc = npcRow.extend({
  services: z.array(text),
  places: z.array(place.extend({ onlyIf })),
  spots: z.array(z.strictObject({ map: whole, x, y })).describe("Where it was recorded"),
  wares: z.array(
    z.strictObject({
      kind: z.enum(["sells", "collector", "crafts", "armor", "skill"]),
      name: text,
      details: maybe,
      gold: whole.nullable(),
      costs: z.array(z.strictObject({ item: text, amount: whole })),
    }),
  ),
  quests: z.array(z.strictObject({ slug: maybe.describe("Nothing if there is no page about it"), name: text, gives: z.boolean().describe("Whether one gets it there") })),
  source,
});

export const questRow = named.extend({
  kind: z.enum(QUEST_KINDS),
  campaign: maybe,
  classes: z.array(text).describe("The only classes that it is for. Without any, it is for all"),
  repeatable: z.boolean(),
  page,
});
export const quest = questRow.extend({
  story: z.strictObject({ campaign: text, chapter: text, place: whole.describe("In the order of the main quests and missions of the campaign") }).nullable().describe("Only of what belongs to the main story"),
  alone: z.boolean().describe("Whether one has to go without a party"),
  difficult: z.boolean().describe("Whether the game says so"),
  needs: z.array(z.strictObject({ kind: text.describe("`profession`, `character`, `level`, `campaign`, `hero` or `other`"), text })),
  before: z.array(text).describe("The names of the quests and missions that come before it"),
  after: z.array(text).describe("The names of those that follow on it"),
  steps: z.array(text).describe("What the quest log says"),
  rewards: z.array(z.strictObject({ what: text, amount: whole, onlyIf })),
  place: place.nullable().describe("Where a mission is. Quests begin where somebody gives them"),
  npcs: z.array(named.extend({ gives: z.boolean().describe("Whether one gets it there") })),
  source,
});

export const pet = named.extend({
  family: text.describe("Our own word for its kind, such as `cat`"),
  damage: text,
  damageIfDire: maybe,
  attackTime: z.number().describe("Seconds"),
  fasterMove: z.number().describe("Percent"),
  fourthAttack: maybe.describe("The skill that each fourth attack is"),
  places: z.array(place.extend({ level: whole })),
  spots: z.array(z.strictObject({ map: whole, level: whole, x, y })).describe("Where it was recorded"),
  picture,
  page,
  source,
});

const cost = z.number().nullable();
export const skillRow = z.strictObject({ id: whole.describe("The number that the game has for it"), slug, name: text, profession, attribute: maybe, type: text, elite: z.boolean(), pveOnly: z.boolean(), picture });
export const skill = skillRow.extend({
  energy: cost,
  adrenaline: cost,
  sacrifice: cost.describe("Percent of the health"),
  upkeep: cost,
  overcast: cost,
  activation: cost.describe("Seconds"),
  recharge: cost.describe("Seconds"),
  effects: z
    .array(z.strictObject({ text, numbers: z.record(text, z.union([z.number(), z.array(z.number())])), attribute: maybe.describe("Whose ranks the numbers go by") }))
    .describe("What it does in our own words. A list of numbers has one for each rank of the attribute, from 0 on"),
  usedBy: z.array(named.extend({ boss: z.boolean() })).describe("Foes. One can capture an elite skill from bosses"),
});

export const boardRow = z.strictObject({
  place: slug,
  name: text,
  map: whole,
  mode,
  kind: z.enum(["map", "farm"]),
  isMission: z.boolean().describe("The team wins a mission there, and does not have to kill everybody"),
  runs: whole.describe("How many runs visitors have simulated there"),
  teams: whole.describe("How many teams are on the leaderboard"),
  page,
});
const member = z.strictObject({ profession: text, secondary: maybe, skills: z.array(z.strictObject({ id: whole, name: text })) });
export const board = boardRow.extend({
  best: z
    .array(
      z.strictObject({
        rank: whole,
        members: z.array(member).describe("The player first"),
        withConsumables: z.boolean(),
        runs: whole,
        cleared: whole.describe("How many runs were won"),
        seconds: z.number().nullable().describe("The mean of the runs that were won"),
        deaths: z.number().describe("The mean of all runs"),
        earlierVersion: z.boolean().describe("The simulation has changed since these runs"),
      }),
    )
    .describe("The best team first"),
});

export const listed = <T extends z.ZodType>(of: T) =>
  z.strictObject({
    total: whole.describe("How many there are in all"),
    offset: whole,
    limit: whole,
    next: maybe.describe("The address of the next part, or `null` at the end"),
    data: z.array(of),
  });
export const bestTeam = z.strictObject({
  rank: whole,
  points: z.number().describe("The mean of all maps or missions. On each map the best team has 100, and one that needs twice as long has 50"),
  members: z.array(member).describe("The player first"),
  withConsumables: z.boolean(),
  runs: whole.describe("On all maps together"),
  cleared: whole.describe("How many runs were won"),
  seconds: z.number().nullable().describe("The mean of the runs that were won"),
  deaths: z.number().describe("The mean of all runs"),
  maps: z.array(z.strictObject({ map: slug, points: z.number(), runs: whole, cleared: whole, seconds: z.number().nullable(), deaths: z.number() })).describe("The maps or missions where it has played"),
  page,
});
