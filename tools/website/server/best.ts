// The best teams of one place, for the bot of Discord and for the page of the day.

import type { Game } from "../src/build-editor/numbers.ts";
import { readTeam, type Team } from "../src/build-editor/team.ts";
import type { Place } from "../src/leaderboard/leaderboard.ts";
import { nameOfTeam } from "../src/leaderboard/words.ts";
import { shortOf } from "../src/measured/links.ts";
import type { Result } from "../src/measured/results.ts";
import { linkTo } from "../src/site/now.ts";
import { teamsFor } from "../src/team-finder/teams.ts";
import type { Knows } from "./knows.ts";

export interface Best {
  name: string;
  team: Team;
  result: Result;
  /** The page of this website that shows it. */
  link: string;
}

/** Those of the leaderboard, and before there are any, those that we have measured. `slug` is that of the place. */
export async function bestTeams(knows: Knows, game: Game, { slug, ...place }: Place & { slug: string }, most: number): Promise<Best[]> {
  const board = await knows.board(place);
  const found = (board?.placed ?? []).slice(0, most).map(async ({ id, name, by, members, result }): Promise<Best[]> => {
    const team = readTeam(game.basics, await knows.tested(id));
    // What people call their teams is not for the servers of others
    return team ? [{ name: nameOfTeam({ name: by === null ? name : null, members }), team, result, link: linkTo("leaderboard", slug, { mode: place.mode, team: id }) }] : [];
  });
  const placed = (await Promise.all(found)).flat();
  const map = game.facts.maps.find((it) => it.id === place.map && !it.farm);
  if (placed.length > 0 || place.farm || place.mode !== "hard" || !map) return placed;
  const [known, measured] = await Promise.all([knows.known(), knows.measured(slug)]);
  const teams = new Map(teamsFor(known, map, place.mode).map((it) => [it.key, it.team]));
  return (measured?.teams ?? [])
    .flatMap((it) => {
      const team = teams.get(it.key);
      return team ? [{ name: shortOf(it.name), team, result: it, link: linkTo("team-finder", null, { map: slug, mode: "hard" }) }] : [];
    })
    .slice(0, most);
}
