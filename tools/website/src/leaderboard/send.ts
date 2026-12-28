// Sends the runs that this browser has played to the leaderboards, some at a time.

import { keep, readKept } from "../site/kept";
import { sendRuns } from "./calls";
import type { Heard } from "./heard";
import { isCounted, outcomeOf, playing, type Played, type Sent } from "./leaderboard";

const OFF = "leaderboard.off";
/** Somebody who does not want it says so, and this browser keeps that. */
export const isSending = () => readKept(OFF) !== true;
export const setSending = (is: boolean) => void keep(OFF, is ? null : true);

/** So long it waits for more, in milliseconds. */
const WAIT = 8_000;
/** So many are sent at once. The server takes no more: server/leaderboard.ts */
const MOST = 200;

/** Runs of the same place and version, by the sign of the place. */
type Waiting = Map<string, { from: Omit<Sent, "teams">; teams: Map<Heard["team"], Played[]> }>;

/** Runs that belong together, in parts that the server takes. */
export function partsOf(all: readonly Heard[]): Sent[] {
  const places: Waiting = new Map();
  for (const { team, run, version } of all) {
    if (version === null || !isCounted(run.seed)) continue;
    const { map, farm, mode } = team;
    const key = JSON.stringify([version, map, farm, mode]);
    const place = places.get(key) ?? { from: { version, map, farm, mode }, teams: new Map() };
    places.set(key, place);
    place.teams.set(team, [...(place.teams.get(team) ?? []), { seed: run.seed, ...outcomeOf(run) }]);
  }
  return [...places.values()].map(({ from, teams }) => ({ ...from, teams: [...teams].map(([team, runs]) => ({ team: withoutNames(team), runs })) }));
}

const withoutNames = (team: Heard["team"]): Sent["teams"][number]["team"] => {
  const { members, ...plays } = playing(team);
  return { ...plays, members: members.map((it) => ({ ...it, name: "" })) };
};

let waiting: Heard[] = [];
let timer: ReturnType<typeof setTimeout> | null = null;

function sendAll() {
  if (timer) clearTimeout(timer);
  timer = null;
  const all = waiting;
  waiting = [];
  // Nobody has to know if it does not work: the results are on the page all the same
  for (const data of partsOf(all)) void sendRuns({ data }).catch(() => null);
}

export function hearRun(one: Heard) {
  if (!isSending()) return;
  if (waiting.length === 0) addEventListener("pagehide", sendAll, { once: true });
  waiting.push(one);
  if (waiting.length >= MOST) sendAll();
  else timer ??= setTimeout(sendAll, WAIT);
}
