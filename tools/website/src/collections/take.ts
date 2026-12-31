// Takes the teams of a collection into the build editor of this browser.

import type { Game } from "../build-editor/numbers";
import { saveTeam, savedTeams } from "../build-editor/store";
import { readTeam, type Team } from "../build-editor/team";
import { rename } from "../account/shelves";
import { playsAs } from "../team-finder/teams";

/** The names under which they can be saved. One that is there already is left out, and another one with the same name gets a number, so that nothing is lost. */
export function newTeams(before: readonly Team[], teams: readonly Team[]): Team[] {
  const all = new Map(before.map((it) => [it.name, it]));
  const added: Team[] = [];
  for (const team of teams) {
    // A number behind the name does not make it another team
    const plain = (it: Team) => it.name.replace(/ \(\d+\)$/, "");
    if ([...all.values()].some((it) => plain(it) === plain(team) && playsAs(it, team))) continue;
    const own = all.has(team.name) ? { ...team, name: rename("team", team, (name) => all.has(name))!.key } : team;
    all.set(own.name, own);
    added.push(own);
  }
  return added;
}

/** So many new teams are in the build editor afterwards. */
export function takeAll(game: Game, contents: readonly unknown[]): number {
  const teams = contents.flatMap((it) => readTeam(game.basics, it) ?? []);
  const added = newTeams(savedTeams(game.basics), teams);
  for (const team of added) if (!saveTeam(game.basics, team)) throw new Error("This browser keeps no more teams.");
  return added.length;
}
