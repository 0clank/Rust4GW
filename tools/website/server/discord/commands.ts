// What our bot can do in Discord. It answers with the same data as the public API and the pages of the website.

import { templateOf } from "../../src/build-editor/rules.ts";
import { MODES, readTeam, type Mode, type Team } from "../../src/build-editor/team.ts";
import type { Game } from "../../src/build-editor/numbers.ts";
import type { Place } from "../../src/leaderboard/leaderboard.ts";
import { SIZES, type Overall } from "../../src/leaderboard/overall.ts";
import { linkToBest, linkToPlaces, nameOfPlace, nameOfTeam, sharesOf, slugOfPlace, tenths } from "../../src/leaderboard/words.ts";
import { shortOf } from "../../src/measured/links.ts";
import type { MeasuredMap } from "../../src/measured/measured.ts";
import type { Result } from "../../src/measured/results.ts";
import { slugOf, type FoeOf, type MapOf } from "../../src/site/data.ts";
import { fileAddress } from "../../src/site/wiki.ts";
import { capital, clock, count, LETTERS } from "../../src/site/words.ts";
import type { Known } from "../../src/team-finder/known.ts";
import { teamsFor } from "../../src/team-finder/teams.ts";
import type { Sources } from "../api/endpoints.ts";
import { links, listed, MOST_CHOICES, MOST_IN_TEXT, ONLY_FOR_YOU, plain, type Message } from "./words.ts";

/** Where the bot reads everything. */
export interface Knows extends Pick<Sources, "file" | "board" | "overall"> {
  game: () => Promise<Game>;
  known: () => Promise<Known>;
  /** What we have measured on a map, by its slug. */
  measured: (map: string) => Promise<MeasuredMap | null>;
  /** A team of the leaderboards. */
  tested: (id: string) => Promise<unknown>;
}

export type Given = Record<string, string>;
export interface Choice {
  name: string;
  value: string;
}
interface Command {
  /** As Discord wants to have it: https://docs.discord.com/developers/interactions/application-commands */
  about: { name: string; description: string; options: object[] };
  suggest: (knows: Knows, text: string) => Promise<Choice[]>;
  answer: (knows: Knows, given: Given, origin: string) => Promise<Message>;
}

const COLOR = 0x6fd6bb;
const TEXT = 3;
const HEROES = "heroes";

const onlyYou = (content: string, buttons?: [label: string, url: string][]): Message => ({ content, flags: ONLY_FOR_YOU, ...(buttons ? { components: links(buttons) } : {}) });

/** Those whose name has all of these words, and first the ones that begin with them. */
function named<T extends { name: string }>(all: readonly T[], text: string): T[] {
  const wanted = slugOf(text);
  const words = wanted.split("-").filter((it) => it !== "");
  const own = all.map((it) => ({ it, slug: slugOf(it.name) })).filter(({ slug }) => words.every((word) => slug.includes(word)));
  const rank = (slug: string) => (slug === wanted ? 0 : slug.startsWith(wanted) ? 1 : slug.includes(`-${wanted}`) ? 2 : 3);
  return own.sort((a, b) => rank(a.slug) - rank(b.slug) || a.it.name.localeCompare(b.it.name)).map(({ it }) => it);
}
/** What was chosen from the list, or the best guess for what somebody has written without the list. */
const chosen = <T extends { name: string }>(all: readonly T[], text: string, slug: (it: T) => string): T | undefined => all.find((it) => slug(it) === text) ?? (slugOf(text) === "" ? undefined : named(all, text)[0]);

// /foe

const levelsOf = (it: FoeOf) => [...new Set(it.levels.map(([normal, hard]) => (hard === null ? `${normal}` : `${normal} (${hard} in hard mode)`)))].join(", ");

const foe: Command = {
  about: {
    name: "foe",
    description: "What a foe can do, what it drops and where it is",
    options: [{ type: TEXT, name: "name", description: "Its name", required: true, autocomplete: true }],
  },
  async suggest(knows, text) {
    const { foes } = await knows.file("foes");
    return named(foes, text).slice(0, MOST_CHOICES).map((it) => ({ name: (it.boss ? `${it.name}, boss` : it.name).slice(0, 100), value: it.slug }));
  },
  async answer(knows, { name = "" }, origin) {
    const [{ foes, skills, places }, { maps }] = await Promise.all([knows.file("foes"), knows.file("maps")]);
    const it = chosen(foes, name, (one) => one.slug);
    if (!it) return onlyYou(`We know no foe called "${plain(name.slice(0, 100))}".`, [["All foes", `${origin}/foes`]]);
    const own = it.skills.map(([at, onlyIf]) => ({ ...skills[at]!, onlyIf }));
    const skillNames = own.sort((a, b) => Number(b.elite) - Number(a.elite)).map((one) => (one.elite ? `**${plain(one.name)}** (elite)` : plain(one.name)));
    const seen = Map.groupBy(it.spots, ([map]) => map);
    const recorded = maps.filter((map) => seen.has(map.id)).map((map) => {
      const here = seen.get(map.id)!;
      const hard = here.filter((spot) => spot[1]).length;
      return `${plain(map.name)} (${Math.max(hard, here.length - hard)})`;
    });
    const fields = [
      ["Skills", listed(skillNames)],
      ["Drops", listed(it.drops.map(([item]) => plain(item)), 500)],
      ["Armor", listed(it.armor.map(([damage, armor]) => `${damage} ${armor}`))],
      ["Weak to", it.weak.join(", ")],
      ["Where", listed([...new Set(it.places.map((at) => plain(places[at]!.name)))], 500)],
      ["How many we have seen", listed(recorded, 500)],
    ].flatMap(([name = "", value = ""]) => (value === "" ? [] : [{ name, value }]));
    return {
      embeds: [
        {
          title: it.name.slice(0, 256),
          url: `${origin}/foes/${it.slug}`,
          description: capital([...(it.boss ? ["boss"] : []), ...(it.profession ? [it.profession] : []), ...(it.levels.length > 0 ? [`level ${levelsOf(it)}`] : []), ...(it.creature ? [it.creature.toLowerCase()] : [])].join(", ")) || "A foe",
          ...(it.picture ? { thumbnail: { url: fileAddress(it.picture) } } : {}),
          fields,
          color: COLOR,
          footer: { text: "From the Guild Wars Wiki and our recordings" },
        },
      ],
      components: links([...(it.spots.length > 0 ? [["See it on the map", `${origin}/map-viewer?foe=${it.slug}`] as [string, string]] : []), ["Everything about it", `${origin}/foes/${it.slug}`]]),
    };
  },
};

// /team

interface Best {
  name: string;
  team: Team;
  result: Result;
  address: string;
}
interface PlaceName {
  name: string;
  slug: string;
  map: number;
  farm: string | null;
  modes: Mode[];
}
const SHOWN_TEAMS = 3;

async function placesIn(knows: Knows): Promise<{ places: PlaceName[]; maps: MapOf[]; game: Game }> {
  const [game, { maps }] = await Promise.all([knows.game(), knows.file("maps")]);
  const places = game.facts.maps.map(({ id, farm, name, modes }) => {
    const place = { map: id, farm: farm ? name : null };
    return { ...place, name: nameOfPlace(place, maps), slug: slugOfPlace(place, maps), modes: farm ? [farm.mode] : MODES.filter((it) => modes[it]) };
  });
  return { places, maps, game };
}

/** The best of the leaderboard, and before there are any, those that we have measured. */
async function bestTeams(knows: Knows, game: Game, { slug, ...place }: Place & { slug: string }, origin: string): Promise<Best[]> {
  const board = await knows.board(place);
  const found = (board?.placed ?? []).slice(0, SHOWN_TEAMS).map(async ({ id, name, by, members, result }): Promise<Best[]> => {
    const team = readTeam(game.basics, await knows.tested(id));
    // What people call their teams is not for the servers of others
    return team ? [{ name: nameOfTeam({ name: by === null ? name : null, members }), team, result, address: `${origin}/leaderboard/${slug}?mode=${place.mode}&team=${id}` }] : [];
  });
  const placed = (await Promise.all(found)).flat();
  const map = game.facts.maps.find((it) => it.id === place.map && !it.farm);
  if (placed.length > 0 || place.farm || place.mode !== "hard" || !map) return placed;
  const [known, measured] = await Promise.all([knows.known(), knows.measured(slug)]);
  const teams = new Map(teamsFor(known, map, place.mode).map((it) => [it.key, it.team]));
  return (measured?.teams ?? [])
    .flatMap((it) => {
      const team = teams.get(it.key);
      return team ? [{ name: shortOf(it.name), team, result: it, address: `${origin}/team-finder?map=${slug}&mode=hard` }] : [];
    })
    .slice(0, SHOWN_TEAMS);
}

const resultOf = (it: Result) => [`${sharesOf(it)} runs cleared`, ...(it.seconds ? [clock(it.seconds)] : []), `${tenths(it.deaths)} deaths in a run`].join(", ");

function linesOf(game: Game, members: Team["members"]): string {
  const lines = members.map((it) => {
    const own = it.skills.flatMap((id) => game.skills.get(id) ?? []);
    const first = own.find((one) => one.elite) ?? own[0];
    const classes = [it.profession, it.secondary].flatMap((one) => (one ? [LETTERS[one]] : [])).join("/");
    return `${it.hero === null ? "You" : "Hero"}, ${classes}: **${first ? plain(first.name) : "no skills"}**\n\`${templateOf(game, it)}\``;
  });
  return listed(lines, MOST_IN_TEXT - 300, "\n");
}

const team: Command = {
  about: {
    name: "team",
    description: "The best team for a map, a mission or a farm in our simulation",
    options: [
      { type: TEXT, name: "map", description: "Where you want to go", required: true, autocomplete: true },
      { type: TEXT, name: "mode", description: "Hard mode if you choose nothing", choices: MODES.map((it) => ({ name: `${capital(it)} mode`, value: it })) },
    ],
  },
  async suggest(knows, text) {
    const { places } = await placesIn(knows);
    return named(places, text).slice(0, MOST_CHOICES).map((it) => ({ name: it.name.slice(0, 100), value: it.slug }));
  },
  async answer(knows, { map = "", mode: wanted }, origin) {
    const { places, game } = await placesIn(knows);
    const place = chosen(places, map, (one) => one.slug);
    if (!place) return onlyYou(`We cannot simulate "${plain(map.slice(0, 100))}" yet.`, [["All places that we can", `${origin}${linkToPlaces()}`]]);
    const mode = [wanted, "hard", ...place.modes].flatMap((it) => place.modes.find((one) => one === it) ?? [])[0]!;
    const all = await bestTeams(knows, game, { map: place.map, farm: place.farm, mode, slug: place.slug }, origin);
    const page = `${origin}/leaderboard/${place.slug}?mode=${mode}`;
    const [best, ...others] = all;
    if (!best) return onlyYou(`Nobody has simulated enough teams for ${plain(place.name)} in ${mode} mode yet. You can change that: open the page, and let your browser help.`, [["Help simulate", page]]);
    return {
      embeds: [
        {
          title: `${place.name}, ${mode} mode`.slice(0, 256),
          url: page,
          description: `**${plain(best.name)}**: ${resultOf(best.result)}\n\n${linesOf(game, best.team.members)}`,
          ...(others.length > 0 ? { fields: [{ name: "Good as well", value: others.map((it) => `[${plain(it.name)}](${it.address}): ${resultOf(it.result)}`).join("\n") }] } : {}),
          color: COLOR,
          footer: { text: "From our simulation, which is not the game itself. You can paste the codes into the game" },
        },
      ],
      components: links([["See the whole team", best.address], ["All teams", page]]),
    };
  },
};

// /best

const best: Command = {
  about: {
    name: "best",
    description: "The best teams overall in our simulation, whatever the map",
    options: [
      { type: TEXT, name: "people", description: "8 if you choose nothing", choices: SIZES.map((it) => ({ name: `${it} people`, value: `${it}` })) },
      { type: TEXT, name: "who", description: "With the player's build if you choose nothing", choices: [{ name: "With the player's build", value: "all" }, { name: "Only the heroes", value: HEROES }] },
      { type: TEXT, name: "mode", description: "Hard mode if you choose nothing", choices: MODES.map((it) => ({ name: `${capital(it)} mode`, value: it })) },
    ],
  },
  suggest: async () => [],
  async answer(knows, { people, who, mode: wanted }, origin) {
    const which: Overall = { size: SIZES.find((it) => `${it}` === people) ?? SIZES[0], isBare: who === HEROES, mode: wanted === "normal" ? "normal" : "hard" };
    const [game, { maps, ranked }] = await Promise.all([knows.game(), knows.overall(which)]);
    const [first, ...others] = ranked.slice(0, SHOWN_TEAMS);
    const page = `${origin}${linkToBest(which)}`;
    const read = first && readTeam(game.basics, await knows.tested(first.id));
    if (!read) return onlyYou(`Nobody has simulated enough teams of ${which.size} in ${which.mode} mode yet. You can change that: open the page, and let your browser help.`, [["Help simulate", page]]);
    const own = <T>(members: readonly T[]) => (which.isBare ? members.slice(1) : [...members]);
    // As with /team, what people call their teams stays on the website
    const nameOf = ({ name, by, members }: (typeof ranked)[number]) => plain(nameOfTeam({ name: by === null ? name : null, members: own(members) }));
    const pointsOf = ({ points, result }: (typeof ranked)[number]) => `${points.toFixed(1)} points, ${resultOf(result)}`;
    return {
      embeds: [
        {
          title: `Best teams of ${which.size}${which.isBare ? ", only the heroes" : ""}, ${which.mode} mode`,
          url: page,
          description: `**${nameOf(first)}**: ${pointsOf(first)}\n\n${linesOf(game, own(read.members))}`,
          ...(others.length > 0 ? { fields: [{ name: "Good as well", value: others.map((it) => `[${nameOf(it)}](${origin}${linkToBest(which, it.id)}): ${pointsOf(it)}`).join("\n") }] } : {}),
          color: COLOR,
          footer: { text: `From our simulation of ${count(maps.length, "map")}, which is not the game itself. You can paste the codes into the game` },
        },
      ],
      components: links([["See the whole team", `${origin}${linkToBest(which, first.id)}`], ["All teams", page]]),
    };
  },
};

export const COMMANDS: readonly Command[] = [foe, team, best];
