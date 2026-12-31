// What the pages say about a heatmap.

import type { Mode } from "../build-editor/team";
import { clock, count } from "../site/words";
import type { Source, Spots, What } from "./heat";

export const NAMES: Record<What, string> = { deaths: "Deaths", fights: "Fights", loot: "Loot" };
export const TITLES: Record<What, string> = { deaths: "Where teams die most", fights: "Where fights take longest", loot: "Where most loot drops" };

/** Of one run on average: `1.4 deaths`, `1:20 of fights` or `2.1 drops`. */
export function wordsOf(what: What, amount: number): string {
  if (what === "fights") return amount > 0 && amount < 1 ? "less than a second of fights" : `${clock(amount)} of fights`;
  const [one, many] = what === "deaths" ? ["death", "deaths"] : ["drop", "drops"];
  if (amount > 0 && amount < 0.05) return `fewer than 0.1 ${many}`;
  const rounded = Math.round(amount * 10) / 10;
  return `${rounded} ${rounded === 1 ? one : many}`;
}

/** `in 3 of 47 runs`, so that nobody takes one bad run for a dangerous place. */
export const inRuns = (some: number | null, all: number) => (some === null || all < 2 ? null : `in ${some} of ${all} runs`);

/** The numbers at the scale, without what they count. */
export const shortOf = (what: What, amount: number) => (amount === 0 ? "0" : what === "fights" ? clock(amount) : amount < 0.05 ? "<0.1" : String(Math.round(amount * 10) / 10));
export const UNITS: Record<What, string> = { deaths: "deaths per run", fights: "minutes of fights per run", loot: "drops per run" };

const nothing = (what: What, { spots }: Spots) => (spots.length > 0 ? "" : what === "deaths" ? " Nobody of the party died." : " There was none.");

/** Where the numbers are from. */
export function fromWhere(source: Source, mode: Mode, what: What, all: Spots): string {
  const from = source === "simulated" ? `Simulated: ${count(all.runs, "known team")}, one run each` : `Recorded in the game: ${count(all.runs, "run")}`;
  return `${from}, ${mode} mode.${nothing(what, all)}`;
}

/** The same for the runs of the own team. */
export const fromYours = (what: What, all: Spots) => (all.runs > 0 ? `Simulated: ${count(all.runs, "run")} of your team.${nothing(what, all)}` : "The runs are not in this browser any more. Let your team play again.");

/** Why there is nothing to show. */
export function whyNot(source: Source, mode: Mode, what: What): string {
  if (source === "recorded") return `Nobody has recorded ${what === "loot" ? "loot" : "a run"} here in ${mode} mode yet.`;
  if (what === "loot") return "The simulation does not play what foes drop, so loot is only from recorded runs.";
  return `Nobody has simulated this map in ${mode} mode yet.`;
}
