// Where the things of an account are in this browser: site/kept.ts

import { LISTS as OWNED } from "../site/owned";
import { textOf } from "../site/same";
import { idOf, MOST_LETTERS, MOST_OF_KIND, type Kind } from "./things";
import type { Here } from "./merge";

/** Lists of things that have names. */
const LISTS = {
  team: { shelf: "build-editor.saved", keyOf: (it: Named) => it.name },
  // Two maps can have ways of the same name
  way: { shelf: "route-planner.saved", keyOf: (it: Named) => `${String(it.map)}/${it.name}` },
} as const;
/** What somebody has and has done: whatever they ticked. */
const TICKED: readonly string[] = Object.values(OWNED);
/** Heroes and classes, the build that they play, and what they ticked. */
const SETTINGS = ["site.have", "site.build", ...TICKED];

/** All that belongs to an account. */
export const SHELVES: readonly string[] = [...Object.values(LISTS).map((it) => it.shelf), ...SETTINGS];

interface Named {
  name: string;
  map?: unknown;
}
const isNamed = (it: unknown): it is Named => typeof (it as Named | null)?.name === "string" && (it as Named).name !== "";
const listOf = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);

/** `read` gives what a shelf has. What is too large for an account only stays on this device. */
export function readHere(read: (shelf: string) => unknown): Here {
  const here = new Map<string, { kind: Kind; key: string; value: unknown }>();
  const add = (kind: Kind, key: string, value: unknown) => {
    if (JSON.stringify(value).length <= MOST_LETTERS) here.set(idOf({ kind, key }), { kind, key, value });
  };
  for (const [kind, { shelf, keyOf }] of Object.entries(LISTS) as [keyof typeof LISTS, (typeof LISTS)["way"]][]) {
    for (const it of listOf(read(shelf)).filter(isNamed).slice(0, MOST_OF_KIND)) add(kind, keyOf(it), it);
  }
  for (const key of SETTINGS) {
    const value = read(key);
    if (value !== null) add("setting", key, value);
  }
  return here;
}

/** Puts it back, but only where something is different, so that no page has to draw anything for nothing. */
export function writeHere(before: Here, after: Here, read: (shelf: string) => unknown, write: (shelf: string, value: unknown) => void) {
  const isSame = (id: string) => {
    const [one, other] = [before.get(id), after.get(id)];
    return one === other || (one !== undefined && other !== undefined && textOf(one.value) === textOf(other.value));
  };
  const changed = new Set([...before.keys(), ...after.keys()].filter((id) => !isSame(id)));
  for (const [kind, { shelf, keyOf }] of Object.entries(LISTS) as [Kind, (typeof LISTS)["way"]][]) {
    if (![...changed].some((id) => id.startsWith(`${kind}/`))) continue;
    // What is not in `before`, such as a thing that is too large, stays as it is
    const others = listOf(read(shelf)).filter((it) => !isNamed(it) || !changed.has(idOf({ kind, key: keyOf(it) })));
    const own = [...changed].flatMap((id) => (after.get(id)?.kind === kind ? [after.get(id)!.value] : []));
    const nameOf = (it: unknown) => (isNamed(it) ? it.name : "");
    write(shelf, [...others, ...own].sort((a, b) => nameOf(a).localeCompare(nameOf(b))));
  }
  for (const key of SETTINGS) {
    const id = idOf({ kind: "setting", key });
    if (changed.has(id)) write(key, after.get(id)?.value ?? null);
  }
}

/** What is ticked on one of two devices is ticked. */
export const join = (_: Kind, key: string, mine: unknown, theirs: unknown): unknown =>
  TICKED.includes(key) ? [...new Set([...listOf(theirs), ...listOf(mine)])] : undefined;

/** "Spirits" becomes "Spirits (2)". */
export function rename(kind: Kind, value: unknown, isTaken: (key: string) => boolean): { key: string; value: unknown } | null {
  if (kind === "setting" || !isNamed(value)) return null;
  const { keyOf } = LISTS[kind];
  const plain = value.name.replace(/ \(\d+\)$/, "");
  for (let number = 2; ; number++) {
    const other = { ...value, name: `${plain} (${number})` };
    if (!isTaken(keyOf(other))) return { key: keyOf(other), value: other };
  }
}
