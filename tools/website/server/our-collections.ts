// The collections that come with the website, and change by themselves with the leaderboards: the best team for each map or mission of a campaign.
// The account of ours shares them: given.ts

import { and, asc, eq } from "drizzle-orm";
import type { Team } from "../src/build-editor/team.ts";
import type { TeamIn } from "../src/collections/collections.ts";
import { CAMPAIGNS } from "../src/site/quests.ts";
import { slugOf, type MapOf } from "../src/site/data.ts";
import { placeOf } from "../src/today/places.ts";
import { ROTATIONS } from "../src/today/rotation.ts";
import { bestTeams } from "./best.ts";
import { asOurs, hashOf, onceIn } from "./given.ts";
import { KNOWS, type Knows } from "./knows.ts";
import { idOfTeam } from "./leaderboard.ts";
import { OURS_ID, withoutNull } from "./shared.ts";
import type { Store } from "./store/open.ts";
import { collection, collectionTeam } from "./store/tables.ts";

interface OurCollection {
  id: string;
  name: string;
  note: string;
  lines: (Omit<typeof collectionTeam.$inferInsert, "collectionId" | "place" | "testedId"> & { testedId: string })[];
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
  const lines = found.flatMap(({ map, best }): OurCollection["lines"] => {
    if (!map || !best) return [];
    const { runs, cleared, seconds } = best.result;
    const team: Team = { ...best.team, name: best.name, map: map.id, farm: null, mode: "hard" };
    return [{ id: `${id}-${map.id}`, testedId: idOfTeam(team), content: withoutNull(team), result: { runs, cleared, seconds } satisfies TeamIn["result"], note: "" }];
  });
  const missing = found.filter((it) => !it.best).map((it) => it.name);
  const note = [
    `For each one the team that ${does} best in our simulation. It changes by itself as soon as there is a better one.`,
    ...(missing.length > 0 ? [`There is no team yet for ${missing.join(", ")}: nobody has sent in a recording of the foes there in hard mode, or no team wins.`] : []),
  ].join("\n\n");
  return { id, name, note, lines };
}

/** Those that have at least one team. Many leaderboards are read for them. */
export const ourCollections = async (knows: Knows): Promise<OurCollection[]> => (await Promise.all(WANTED.map((it) => make(knows, it)))).filter((it) => it.lines.length > 0);

/** Brings all of them up to date, but not those that somebody has changed or deleted. Only another team is a change that the list tells. */
export async function giveCollections(store: Store, knows: Knows, at = new Date()): Promise<void> {
  const all = await ourCollections(knows);
  await asOurs(store, at, async (work, before, done) => {
    for (const { lines, ...about } of all) {
      const { id } = about;
      const [key, hash] = [`collection ${id}`, hashOf([about, lines])];
      const last = before.get(key);
      if (last?.hash === hash) continue;
      let changedAt = at;
      if (last) {
        const [own] = await work.select({ id: collection.id }).from(collection).where(and(eq(collection.id, id), eq(collection.changedAt, last.at))).for("update");
        if (!own) continue;
        const there = await work.select({ id: collectionTeam.id, testedId: collectionTeam.testedId }).from(collectionTeam).where(eq(collectionTeam.collectionId, id)).orderBy(asc(collectionTeam.place));
        const teamsOf = (some: readonly { id: string; testedId: string | null }[]) => some.map((it) => `${it.id} ${it.testedId}`).join();
        if (teamsOf(there) === teamsOf(lines)) changedAt = last.at;
        await work.update(collection).set({ ...about, changedAt }).where(eq(collection.id, id));
        await work.delete(collectionTeam).where(eq(collectionTeam.collectionId, id));
      } else await work.insert(collection).values({ ...about, userId: OURS_ID, createdAt: at, changedAt });
      await work.insert(collectionTeam).values(lines.map((it, place) => ({ ...it, collectionId: id, place })));
      await done({ key, hash, at: changedAt });
    }
  });
}

/** From then on, server/background.ts brings them up to date. */
export const firstCollections = onceIn("Our collections", (store) => giveCollections(store, KNOWS));
