// What the server has for the tours of the missions. The browser makes the film of it: src/flight

import type { Story, StoryPart } from "../src/campaign/story.ts";
import type { BotRoute, RouteLeg, RouteStep } from "../src/community/routes.ts";
import type { Stop, StopKind } from "../src/flight/flight.ts";
import { goingThrough, type Named, type Told, type Tour, type TourLeg, type TourRow } from "../src/flight/tour.ts";
import type { Point } from "../src/route-planner/way.ts";
import type { Files } from "../src/site/data.ts";

/** Such a step is about the way to a place, and is told at its beginning. */
const GOES = /^(Bonus: )?(to|into|through|back|up to|behind|over|with|bring|escape|leaving|way|go|the heroes go)\b/i;
const KINDS: [StopKind, RegExp][] = [
  ["boss", /^(Bonus: )?(kill|defeat|destroy)\b/i],
  ["danger", /\b(guard|protect|hold|defend|secure)\b/i],
  ["door", /\b(gate|door|lever|bridge|drawbridge)\b/i],
];
/** What happens within so many units is one stop. */
const SAME = 300;

const isNear = (a: Point, b: Point) => Math.hypot(a[0] - b[0], a[1] - b[1]) <= SAME;

function kindOf({ name, parts }: RouteStep): StopKind {
  if (parts.some((it) => it.do === "talk")) return "ally";
  return KINDS.find(([, words]) => words.test(name))?.[0] ?? "task";
}

/** The steps of our bot as stops. `before` is told at the start. */
export function stopsOf(steps: readonly RouteStep[], start: Point, before: string[] = []): Stop[] {
  const all: Stop[] = [];
  const told = new Set<string>();
  let here = start;
  for (const name of before) all.push({ is: "start", at: start, title: name });
  for (const step of steps) {
    const places = step.parts.flatMap((it) => it.points);
    const there = places.at(-1) ?? here;
    const { name } = step;
    if (name) {
      const last = all.at(-1);
      if (GOES.test(name)) all.push({ is: kindOf(step), at: here, title: name, isBrief: true });
      // Such as talking to somebody and then taking something there
      else if (last && !last.isBrief && isNear(last.at, there)) {
        if (last.title !== name) last.text = last.text ? `${last.text} ${name}.` : `${name}.`;
      }
      // The same once more is only told on the way
      else all.push({ is: kindOf(step), at: there, title: name, ...(told.has(name) ? { isBrief: true } : {}) });
      told.add(name);
    }
    here = there;
  }
  return all;
}

/** The bosses of a map. Of one who can be at several places nobody knows where it is this time. */
export function bossesOn({ foes }: Files["foes"], map: number): Named[] {
  return foes.flatMap(({ name, about }) => {
    const own = about.filter((it) => it.map === map);
    return own.map(({ x, y, hardOnly, seldom, when }): Named => {
      const onlyIf = [own.length > 1 && "at one of several places", hardOnly && "only in hard mode", seldom && "not always there", ...when].filter((it) => typeof it === "string");
      return { name, at: [x, y], ...(onlyIf.length > 0 ? { onlyIf: onlyIf.join(", ") } : {}) };
    });
  });
}

const hasWay = ({ town, walk }: RouteLeg) => !town && walk !== undefined && !walk.outpost && walk.lines.length > 0;

function legsOf(route: BotRoute, told: Told | undefined, regionOf: (map: number) => string | null, foes: Files["foes"]): TourLeg[] {
  // What is done in the outpost, such as talking to the one who begins the mission
  const before = route.legs.filter((it) => it.town).flatMap((it) => it.steps.map((step) => step.name).filter(Boolean));
  return route.legs.filter(hasWay).map(({ map, steps, walk }, at) => {
    const lines = walk!.lines.map((it) => (told?.through && at === 0 ? goingThrough(it, told.through) : it));
    const stops = told ? (at === 0 ? told.stops : []) : stopsOf(steps, lines[0]![0]!, at === 0 ? before : []);
    return { map, region: regionOf(map), lines, stops, bosses: bossesOn(foes, map) };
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
    const legs = route ? legsOf(route, own, regionOf, foes) : [];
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
