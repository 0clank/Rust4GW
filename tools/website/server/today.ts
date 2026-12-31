// The Zaishen quests of a day, with where they lead and the best team that we know for it.

import type { Game } from "../src/build-editor/numbers.ts";
import { readTeam, type Mode, type Team } from "../src/build-editor/team.ts";
import { sizeOfPlace, type Overall } from "../src/leaderboard/overall.ts";
import { linkToBest, nameOfTeam } from "../src/leaderboard/words.ts";
import type { Point } from "../src/site/board.tsx";
import type { Files, FoeOf, MapOf } from "../src/site/data.ts";
import { linkTo, nameOfMap } from "../src/site/now.ts";
import { placeOf, type PlaceOfQuest } from "../src/today/places.ts";
import { questsOf, ZAISHEN, type Zaishen } from "../src/today/rotation.ts";
import type { QuestOfDay, Target, TeamOfDay, Today } from "../src/today/today.ts";
import { bestTeams, type Best } from "./best.ts";
import type { Knows } from "./knows.ts";

const WIKI = "https://wiki.guildwars.com/wiki/";

/** Hard mode first: it gives more, and there our teams were measured. A vanquish is only possible there. */
const modesOf = (kind: Zaishen): readonly Mode[] => (kind === "vanquish" ? ["hard"] : ["hard", "normal"]);

const pointOf = ([, , , x, y]: FoeOf["spots"][number]): Point => [Math.round(x), Math.round(y)];

function targetOf(foe: FoeOf, skills: Files["foes"]["skills"]): Target {
  const elites = new Map(foe.skills.map(([at]) => skills[at]!).filter((it) => it.elite).map((it) => [it.name, { name: it.name, profession: it.profession }]));
  return { slug: foe.slug, name: foe.name, profession: foe.profession, picture: foe.picture, elites: [...elites.values()] };
}

/** Where they were recorded, and otherwise where a list has them. */
function marksOf(targets: readonly FoeOf[], map: MapOf | null): Pick<QuestOfDay, "marks" | "isAboutRight"> {
  const recorded = targets.flatMap((it) => it.spots.filter(([id]) => id === map?.id).map(pointOf));
  if (recorded.length > 0) return { marks: recorded, isAboutRight: false };
  return { marks: targets.flatMap((it) => it.about.filter((one) => one.map === map?.id).map((one): Point => [Math.round(one.x), Math.round(one.y)])), isAboutRight: true };
}

function shown(game: Game, { name, link, result, team }: Best, isFromHere: boolean): TeamOfDay {
  const heroes = new Map(game.facts.heroes.map((it) => [it.id, it.name]));
  const members = team.members.map((it) => ({
    name: it.hero === null ? "You" : (heroes.get(it.hero) ?? "Hero"),
    profession: it.profession,
    skills: it.skills.map((id) => {
      const skill = game.skills.get(id);
      return { name: skill?.name ?? "", profession: skill?.profession ?? null, elite: skill?.elite ?? false };
    }),
  }));
  return { name, mode: team.mode, result, link, members, isFromHere };
}

/** The best team of all maps or missions for as many people. */
async function bestOverall(knows: Knows, game: Game, which: Overall): Promise<TeamOfDay | null> {
  const [first] = (await knows.overall(which)).ranked;
  const team: Team | null = first ? readTeam(game.basics, await knows.tested(first.id)) : null;
  if (!first || !team) return null;
  // As in Discord, where this is shown too, not what people call their teams
  const name = nameOfTeam({ name: first.by === null ? first.name : null, members: first.members });
  return shown(game, { name, team: { ...team, mode: which.mode }, result: first.result, link: linkToBest(which, first.id) }, false);
}

async function teamFor(knows: Knows, game: Game, kind: Zaishen, map: MapOf | null): Promise<TeamOfDay | null> {
  const place = game.facts.maps.find((it) => it.id === map?.id && !it.farm);
  // Rather a team that wins in normal mode than one that never wins in hard mode
  let lost: TeamOfDay | null = null;
  for (const mode of modesOf(kind)) {
    if (!map || !place?.modes[mode]) continue;
    const [best] = await bestTeams(knows, game, { map: map.id, farm: null, mode, slug: map.slug }, 1);
    if (!best) continue;
    const here = shown(game, { ...best, team: { ...best.team, mode } }, true);
    if (best.result.cleared > 0) return here;
    lost ??= here;
  }
  return lost ?? bestOverall(knows, game, { on: kind === "mission" ? "missions" : "maps", size: sizeOfPlace(place ?? { party: null }), mode: "hard" });
}

function wikiOf(kind: Zaishen, name: string, { targets: [first] }: PlaceOfQuest, mission: Files["quests"]["quests"][number] | undefined): string {
  if (first) return first.source;
  if (mission) return mission.source;
  return WIKI + encodeURIComponent((kind === "vanquish" ? `${name} (Zaishen vanquish)` : name).replaceAll(" ", "_"));
}

export async function todayOf(knows: Knows, day: string): Promise<Today> {
  const [game, { maps }, foes, { quests }] = await Promise.all([knows.game(), knows.file("maps"), knows.file("foes"), knows.file("quests")]);
  const names = questsOf(day);
  const all = ZAISHEN.map(async (kind): Promise<QuestOfDay> => {
    const name = names[kind];
    const place = placeOf(kind, name, maps, foes);
    const { map, where, levels, targets } = place;
    // Missions of Eye of the North are main quests in the wiki, and one of them is only called like its map
    const mission = kind === "mission" ? quests.find((it) => (it.kind === "mission" || it.kind === "main") && (it.name === name || it.name === map?.name)) : undefined;
    return {
      kind,
      name,
      where,
      map: map && { id: map.id, slug: map.slug, name: nameOfMap(map), hasGround: map.hasGround },
      levels,
      targets: targets.map((it) => targetOf(it, foes.skills)),
      ...marksOf(targets, map),
      foes: map ? foes.foes.flatMap((it) => it.spots.filter(([id, hard]) => id === map.id && hard === 1).map(pointOf)) : [],
      page: mission ? linkTo(mission.story ? "campaign" : "quests", mission.slug) : null,
      wiki: wikiOf(kind, name, place, mission),
      isPlayable: game.facts.maps.some((it) => it.id === map?.id && !it.farm),
      // The quests are worth a look without a team too
      team: await teamFor(knows, game, kind, map).catch((error: unknown) => {
        console.error(error);
        return null;
      }),
    };
  });
  return { day, quests: await Promise.all(all) };
}
