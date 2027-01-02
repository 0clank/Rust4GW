// The builds and teams of the PvX wiki, as the account of ours shares them: given.ts

import { newTeam } from "../src/build-editor/team.ts";
import type { Game } from "../src/build-editor/numbers.ts";
import { addressOf, freePlaces, loadPresets, memberFrom, teamOfPage, type BuildPreset, type Presets } from "../src/build-editor/presets.ts";
import { candidates } from "../src/measured/known.ts";
import { buildOf, ofPlayersOnly } from "../src/shared/builds.ts";
import { heroesOf } from "../src/shared/heroes.ts";
import { ANY_MAP, type BuildKind } from "../src/shared/shared.ts";
import { slugOf } from "../src/site/data.ts";
import { capital } from "../src/site/words.ts";
import type { Gift } from "./given.ts";
import { rowFor } from "./shared.ts";

/** A page of a team has builds for its heroes, and sometimes some for the player. */
interface One {
  kind: BuildKind;
  preset: BuildPreset;
  /** All pages that have this build. */
  pages: string[];
}

function buildsOf(game: Game, { builds, teams }: Presets): One[] {
  const sign = (kind: BuildKind, { build }: Pick<BuildPreset, "build">) => JSON.stringify([kind, buildOf("", "", memberFrom(game, build), kind).member]);
  const ofPlayers = new Set(teams.flatMap(({ player }) => (player ? [sign("build", { build: player })] : [])));
  const all = new Map<string, One>();
  for (const preset of builds) {
    const isForPlayer = !teamOfPage(preset.page) || ofPlayers.has(sign("build", preset)) || ofPlayersOnly(game, memberFrom(game, preset.build)).length > 0;
    const kind = isForPlayer ? "build" : "hero";
    const key = sign(kind, preset);
    const before = all.get(key);
    if (!before) all.set(key, { kind, preset, pages: [preset.page] });
    else if (!before.pages.includes(preset.page)) before.pages.push(preset.page);
  }
  return [...all.values()];
}

/** Each name once for each kind. Those that several have say what is different: the class, or the team. */
function namesOf(all: readonly One[]): string[] {
  const times = (names: readonly string[]) => Map.groupBy(names, (it) => it.toLowerCase());
  const names = (of: (it: One) => string) => all.map((it) => `${it.kind} ${of(it)}`);
  const plain = times(names(({ preset }) => preset.name));
  const longer = ({ kind, preset: { name, page, build } }: One) =>
    plain.get(`${kind} ${name}`.toLowerCase())!.length === 1 ? name : `${name} (${teamOfPage(page) ?? capital(build.profession)})`;
  const seen = new Map<string, number>();
  return all.map((it) => {
    const name = longer(it);
    // Two names can become the same address
    const key = `${it.kind} ${slugOf(name)}`;
    const number = (seen.get(key) ?? 0) + 1;
    seen.set(key, number);
    return number === 1 ? name : `${name}, ${number}`;
  });
}

const from = (pages: readonly string[]) => pages.map((it) => `From the PvX wiki: ${addressOf(it)}`);

export async function sharedPresets(game: Game): Promise<Gift[]> {
  const presets = await loadPresets();
  const all = buildsOf(game, presets);
  const names = namesOf(all);
  const builds = all.map(({ kind, preset: { build }, pages }, at): Gift => {
    const name = names[at]!;
    const free = freePlaces(build);
    const note = [...(free ? [`${capital(free)}.`] : []), ...from(pages)].join("\n");
    // A hero build can have the name of one for the player, and no two things have the same address
    return { id: kind === "hero" ? `${slugOf(name)}-hero` : slugOf(name), ...rowFor(game, { kind, content: buildOf(name, "", memberFrom(game, build), kind), note }) };
  });
  const teams = candidates(game, presets, newTeam(game.basics).map).map(({ key, team }, at): Gift => {
    // Many pages leave it to the player what to play
    const what = presets.teams[at]!.player ? { kind: "team" as const, content: team } : { kind: "heroes" as const, content: heroesOf(team) };
    return { id: key, ...rowFor(game, { ...what, note: team.notes }), map: ANY_MAP };
  });
  return [...teams, ...builds];
}
