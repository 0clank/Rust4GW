// What the server has for the tours of the missions. The browser makes the film of it: src/flight

import type { Story, StoryPart } from "../src/campaign/story.ts";
import type { BotRoute, RouteLeg } from "../src/community/routes.ts";
import { stopsOf } from "../src/flight/steps.ts";
import { goingThrough, type Named, type Told, type Tour, type TourLeg, type TourRow } from "../src/flight/tour.ts";
import type { Files } from "../src/site/data.ts";

/** The bosses of a map. Of one who can be at several places nobody knows where it is this time. */
export function bossesOn({ foes }: Files["foes"], map: number): Named[] {
  return foes.flatMap(({ name, about, profession }) => {
    const own = about.filter((it) => it.map === map);
    return own.map(({ x, y, hardOnly, seldom, when }): Named => {
      const onlyIf = [own.length > 1 && "at one of several places", hardOnly && "only in hard mode", seldom && "not always there", ...when].filter((it) => typeof it === "string");
      return { name, at: [x, y], profession, ...(onlyIf.length > 0 ? { onlyIf: onlyIf.join(", ") } : {}) };
    });
  });
}

const hasWay = ({ town, walk }: RouteLeg) => !town && walk !== undefined && !walk.outpost && walk.lines.length > 0;

function legsOf(route: BotRoute, told: Told | undefined, hasGround: ReadonlySet<number>, regionOf: (map: number) => string | null, foes: Files["foes"]): TourLeg[] {
  // What is done in the outpost, such as talking to the one who begins the mission
  const before = route.legs.filter((it) => it.town).flatMap((it) => it.steps.map((step) => step.name).filter(Boolean));
  return route.legs.filter((it) => hasWay(it) && hasGround.has(it.map)).map(({ map, steps, walk }, at) => {
    const lines = walk!.lines.map((it) => (told?.through && at === 0 ? goingThrough(it, told.through) : it));
    const stops = told ? (at === 0 ? told.stops : []) : stopsOf(steps, lines[0]![0]!, at === 0 ? before : []);
    const own = at === 0 ? (told?.bosses ?? []) : [];
    const bosses = [...own, ...bossesOn(foes, map).filter((it) => own.every(({ name }) => name !== it.name))];
    return { map, region: regionOf(map), lines, stops, bosses };
  });
}

/** All missions of the story. Of those that nobody has recorded there is only what the wiki tells. */
export function toursOf(
  { story, quests, maps, foes }: { story: Story } & Pick<Files, "quests" | "maps" | "foes">,
  routes: readonly BotRoute[],
  told: Readonly<Record<string, Told>>,
): Tour[] {
  const regions = new Map(maps.maps.map((it) => [it.id, it.region]));
  const regionOf = (map: number) => regions.get(map) ?? null;
  const hasGround = new Set(maps.maps.filter((it) => it.hasGround).map((it) => it.id));
  const about = new Map(quests.quests.map((it) => [it.slug, it]));
  const tourOf = (campaign: string, { slug, name, steps }: StoryPart): Tour => {
    const [quest, own] = [about.get(slug), told[slug]];
    const route = routes.find((it) => it.kind === "campaign" && it.quests?.includes(slug));
    const legs = route ? legsOf(route, own, hasGround, regionOf, foes) : [];
    const map = quest?.place == null ? null : (quests.places[quest.place]?.map ?? null);
    const known = legs.length > 0 ? (own ? "all" : "way") : map !== null && hasGround.has(map) ? "land" : "nothing";
    if (known === "land") legs.push({ map: map!, region: regionOf(map!), lines: [], stops: [], bosses: bossesOn(foes, map!) });
    return { slug, name, campaign, known, ...(own && known === "all" ? { party: own.party, times: own.times } : {}), legs, tasks: steps, source: quest?.source ?? null };
  };
  return story.campaigns.flatMap(({ name, chapters }) => {
    const parts = chapters.flatMap((it) => it.parts).filter((it) => it.isMission);
    // Some are in the chapters of several classes
    return [...new Map(parts.map((it) => [it.slug, it])).values()].map((it) => tourOf(name, it));
  });
}

export const rowOf = ({ slug, name, campaign, known, legs }: Tour): TourRow => ({
  slug,
  name,
  campaign,
  known,
  stops: legs.reduce((sum, it) => sum + it.stops.filter((stop) => !stop.isBrief).length, 0),
  bosses: new Set(legs.flatMap((it) => it.bosses.map((boss) => boss.name))).size,
});
