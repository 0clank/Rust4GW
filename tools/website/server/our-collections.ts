// Our own collections, which change by themselves with the leaderboards: the best team for each map or mission of a campaign.

import type { Team } from "../src/build-editor/team.ts";
import type { Collection, CollectionRow, TeamIn } from "../src/collections/collections.ts";
import { CAMPAIGNS } from "../src/site/quests.ts";
import { slugOf, type MapOf } from "../src/site/data.ts";
import { placeOf } from "../src/today/places.ts";
import { ROTATIONS } from "../src/today/rotation.ts";
import { bestTeams } from "./best.ts";
import type { Knows } from "./knows.ts";
import { idOfTeam } from "./leaderboard.ts";
import { withoutNull } from "./shared.ts";

export interface OurCollection {
  about: Collection;
  /** The teams themselves, by their lines. */
  teams: Map<string, Team>;
}

/** The continent of each campaign, as players call it. */
const LANDS: Record<string, string> = { Prophecies: "Tyria", Factions: "Cantha", Nightfall: "Elona", "Eye of the North": "the Far North" };

interface Wanted {
  id: string;
  name: string;
  /** What the teams do there. */
  does: string;
  places: (all: readonly MapOf[]) => { name: string; map: MapOf | null }[];
}

/** Some maps have no region in our database, and then no campaign either. The far north is on the continent of Tyria, but always has one. */
const OF_CONTINENT: Record<string, string> = { tyria: "Prophecies", cantha: "Factions", elona: "Nightfall" };
const isOf = (map: MapOf | null, campaign: string) => (map?.campaign ?? OF_CONTINENT[map?.continent ?? ""]) === campaign;

/** https://wiki.guildwars.com/wiki/Vanquisher and https://wiki.guildwars.com/wiki/Guardian */
const WANTED: Wanted[] = CAMPAIGNS.flatMap((campaign) => {
  const land = LANDS[campaign]!;
  const slug = slugOf(land);
  return [
    {
      id: `vanquish-${slug}`,
      name: `Vanquish all of ${land}`,
      does: "clears it",
      places: (all) => ROTATIONS.vanquish.names.map((name) => ({ name, map: placeOf("vanquish", name, all, { foes: [], places: [] }).map })).filter((it) => isOf(it.map, campaign)),
    },
    { id: `missions-${slug}`, name: `All missions of ${land} in hard mode`, does: "wins it", places: (all) => all.filter((it) => it.what === "mission" && isOf(it, campaign)).map((map) => ({ name: map.name, map })) },
  ];
});

async function make(knows: Knows, { id, name, does, places }: Wanted): Promise<OurCollection> {
  const [game, files] = await Promise.all([knows.game(), knows.file("maps")]);
  const wanted = places(files.maps).sort((a, b) => a.name.localeCompare(b.name));
  const found = await Promise.all(
    wanted.map(async ({ name, map }) => {
      const isPlayable = game.facts.maps.some((it) => it.id === map?.id && !it.farm && it.modes.hard);
      const [best] = map && isPlayable ? await bestTeams(knows, game, { map: map.id, farm: null, mode: "hard", slug: map.slug }, 1) : [];
      return { name, map, best: best && best.result.cleared > 0 ? best : null };
    }),
  );
  const teams = new Map<string, Team>();
  const lines = found.flatMap(({ map, best }): TeamIn[] => {
    if (!map || !best) return [];
    const { name, team, result, link } = best;
    teams.set(map.slug, { ...team, name, map: map.id, farm: null, mode: "hard" });
    const { runs, cleared, seconds } = result;
    return [{ id: map.slug, name, by: null, shared: null, tested: null, link, map: map.id, farm: null, mode: "hard", classes: team.members.map((it) => it.profession), stars: null, ratings: 0, result: { runs, cleared, seconds }, note: "" }];
  });
  const about: Collection = {
    id,
    name,
    by: null,
    isMine: false,
    saved: 0,
    isSaved: false,
    changedAt: null,
    note: `For each one the team that ${does} best in our simulation. It changes by itself as soon as there is a better one.`,
    isHidden: false,
    teams: lines,
    missing: found.filter((it) => !it.best).map((it) => it.name),
  };
  return { about, teams };
}

/** Many leaderboards are read for them, so they stay for a while. */
const FRESH = 10 * 60_000;
let read: { knows: Knows; until: number; made: Promise<OurCollection[]> } | null = null;

/** Those that have at least one team. */
export function ourCollections(knows: Knows, now = Date.now()): Promise<OurCollection[]> {
  if (read?.knows === knows && read.until > now) return read.made;
  // What we have measured is there without the leaderboards too
  let failed: unknown = null;
  const all: Knows = {
    ...knows,
    board: (place) =>
      knows.board(place).catch((error: unknown) => {
        failed ??= error;
        return null;
      }),
  };
  const made = Promise.all(WANTED.map((it) => make(all, it))).then((all) => {
    if (failed) console.error("Our collections are without the leaderboards:", failed);
    return all.filter((it) => it.about.teams.length > 0);
  });
  read = { knows, until: now + FRESH, made };
  made.catch(() => (read = null));
  return made;
}

const unique = <T>(all: T[]) => [...new Set(all)];
export const rowOf = ({ about: { note: _, isHidden: __, missing: ___, teams, ...it } }: OurCollection): CollectionRow => ({
  ...it,
  teams: teams.length,
  maps: unique(teams.map((one) => one.map)),
  modes: unique(teams.map((one) => one.mode)),
  classes: unique(teams.flatMap((one) => one.classes.slice(0, 1))),
});

/** The same teams for somebody who wants to change one of ours. */
export const linesOfOurs = ({ about: { name, teams: lines }, teams }: OurCollection) => ({
  name,
  note: "",
  lines: lines.flatMap(({ id, note }) => {
    const team = teams.get(id);
    return team ? [{ sharedId: null, testedId: idOfTeam(team), content: withoutNull(team), note }] : [];
  }),
});
