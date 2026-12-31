import type { Game } from "../build-editor/numbers";
import { readTeam, type Team } from "../build-editor/team";
import { askTested } from "./calls";
import type { Place, Placed } from "./leaderboard";

/** A team of a leaderboard with all that it has, to be played at `place`. `null` if it is not there any more. */
export async function openTested(game: Game, of: Pick<Placed, "id" | "name">, place: Place): Promise<Team | null> {
  const read = readTeam(game.basics, JSON.parse(await askTested({ data: { id: of.id } })));
  if (!read) return null;
  const heroes = new Map(game.facts.heroes.map((it) => [it.id, it.name]));
  const members = read.members.map((it) => ({ ...it, name: it.hero === null ? "You" : (heroes.get(it.hero) ?? "Hero") }));
  const { map, farm, mode } = place;
  return { ...read, map, farm, mode, members, name: of.name ?? `Leaderboard ${of.id.slice(0, 4)}` };
}
