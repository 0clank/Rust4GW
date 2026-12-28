// What somebody has: classes to play, heroes, and skills. It is in the address, and stays in this browser.

import { slugOf } from "../site/data";
import { keep, readKept } from "../site/kept";

export const MOST_MERCENARIES = 8;

export interface Have {
  /** The classes one plays. None means all. */
  classes: string[];
  /** Slugs of the heroes that one does not have. */
  without: string[];
  mercenaries: number;
  /** Skills that are only for PvE. */
  pve: boolean;
  /** Only elite skills that are ticked in the database of foes. */
  onlyMine: boolean;
  /** What one plays in every team: a known build, or a code of the game (build.ts). */
  build: string | null;
}

export const EVERYTHING: Have = { classes: [], without: [], mercenaries: MOST_MERCENARIES, pve: true, onlyMine: false, build: null };

/** The part of the address for each, and nothing for what most people have. */
export const inAddress = ({ classes, without, mercenaries, pve, onlyMine, build }: Have): Record<string, string | null> => ({
  play: classes.join(".") || null,
  without: without.join(".") || null,
  mercenaries: mercenaries === MOST_MERCENARIES ? null : String(mercenaries),
  pve: pve ? null : "no",
  elites: onlyMine ? "mine" : null,
  build,
});

export const HAVE = "site.have";
const listIn = (text: string | null | undefined) => (text ? text.split(".").filter((it) => it !== "") : []);

function from(values: { get: (name: string) => string | null | undefined }): Have {
  const mercenaries = values.get("mercenaries");
  return {
    classes: listIn(values.get("play")),
    without: listIn(values.get("without")),
    mercenaries: mercenaries && /^\d$/.test(mercenaries) ? Math.min(MOST_MERCENARIES, Number(mercenaries)) : MOST_MERCENARIES,
    pve: values.get("pve") !== "no",
    onlyMine: values.get("elites") === "mine",
    build: values.get("build") || null,
  };
}

/** A link says what its sender has. Without that, it is what this browser knows. */
export function readHave(search: string): Have {
  const address = new URLSearchParams(search);
  if (Object.keys(inAddress(EVERYTHING)).some((it) => address.has(it))) return from(address);
  const kept = readKept(HAVE);
  const known = new Map(typeof kept === "object" && kept !== null ? Object.entries(kept).map(([name, value]) => [name, String(value ?? "")]) : []);
  return from(known);
}
export const keepHave = (have: Have) => keep(HAVE, inAddress(have));

export const toggled = (all: string[], one: string) => (all.includes(one) ? all.filter((it) => it !== one) : [...all, one]);
export const isOwned = ({ without }: Have, hero: string) => !without.includes(slugOf(hero));
