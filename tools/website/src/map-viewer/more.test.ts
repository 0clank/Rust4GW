import { expect, test } from "vitest";
import type { MeasuredMap, MeasuredTeam } from "../measured/measured";
import { moreAbout } from "./more";

const team = (key: string, cleared: number): MeasuredTeam => ({ key, name: `7 Hero ${key}`, classes: [], runs: 10, cleared, deaths: 1, seconds: 1_500, left: 0 });
const danger = { group: 1, at: [0, 0] as [number, number], foes: [], boss: null, deaths: 9, wipes: 2, by: [], skills: [] };
const measured = (teams: MeasuredTeam[], dangers = 7): MeasuredMap => ({ map: 239, runs: 90, party: 8, teams, way: [], dangers: Array.from({ length: dangers }, () => danger) });
const told = (all: MeasuredMap) => moreAbout("wajjun-bazaar", { runs: all.runs, party: 8, best: all.teams[0]! }, all).map(({ title, about }) => `${title}: ${about}`);

test("tells what each page has for this map, and leads there", () => {
  const all = measured([team("Mesmerway", 10), team("Beasts", 10), team("Minions", 9)]);
  expect(told(all)).toEqual(["Vanquish guide: Let your team play here and see what is dangerous for it", "Team finder: 2 teams always clear it", "Route planner: Draw a way and let your team walk it"]);
  const links = moreAbout("wajjun-bazaar", { runs: 90, party: 8, best: all.teams[0]! }, all).map(({ link }) => link);
  expect(links).toEqual(["/vanquish-guide/wajjun-bazaar", "/team-finder?map=wajjun-bazaar&mode=hard", "/route-planner?map=wajjun-bazaar"]);
});

test("names the best team if none is safe", () => {
  expect(told(measured([team("Mesmerway", 6)], 1)).slice(0, 2)).toEqual(["Vanquish guide: Let your team play here and see what is dangerous for it", "Team finder: Mesmerway: cleared in 6 of 10 runs"]);
});

test("only has the planner where nobody has played yet", () => {
  expect(moreAbout("the-marketplace", null, null).map(({ title }) => title)).toEqual(["Route planner"]);
});
