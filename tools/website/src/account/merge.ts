// Brings what is on this device together with what the account has. Nothing that somebody made may be lost: if two devices have changed the
// same team, both of them stay.

import { hashOf } from "../team-finder/hash";
import { textOf } from "../site/same";
import { idOf, MOST_AT_ONCE, type Kind, type Put, type Thing } from "./things";

/** What this device knows of the account. */
export interface Known {
  user: string;
  since: number;
  /** What was the same here and there the last time, by its ID. */
  same: Record<string, { version: number; sign: string }>;
}

/** What is on this device, by its ID. */
export type Here = ReadonlyMap<string, { kind: Kind; key: string; value: unknown }>;

export const nothingKnown = (user: string): Known => ({ user, since: 0, same: {} });

const DELETED = "deleted";
const signOf = (value: unknown) => (value === null ? DELETED : hashOf(textOf(value)));

const parts = (id: string) => {
  const at = id.indexOf("/");
  return { kind: id.slice(0, at) as Kind, key: id.slice(at + 1) };
};

/** What was changed here since the last time. */
export function changesOf({ same }: Known, here: Here): Put[] {
  const changed = [...here.values()].filter((it) => same[idOf(it)]?.sign !== signOf(it.value));
  const deleted = Object.entries(same).filter(([id, { sign }]) => sign !== DELETED && !here.has(id));
  return [
    ...changed.map(({ kind, key, value }): Put => ({ kind, key, value, base: same[idOf({ kind, key })]?.version ?? 0 })),
    ...deleted.map(([id, { version }]): Put => ({ ...parts(id), value: null, base: version })),
  ].slice(0, MOST_AT_ONCE);
}

/** Both of them in one. `undefined` if one has to choose. */
type Join = (kind: Kind, key: string, mine: unknown, theirs: unknown) => unknown;

/** A free name for the one of this device. */
type Rename = (kind: Kind, value: unknown, isTaken: (key: string) => boolean) => { key: string; value: unknown } | null;

/** What the account has, brought into what is here. Nothing is here that `here` does not say, because pages may go on changing things. */
export function takenIn(known: Known, here: Here, things: readonly Thing[], { join, rename }: { join: Join; rename: Rename }): { known: Known; here: Here } {
  const next = new Map(here);
  const same = { ...known.same };
  const coming = new Set(things.map(idOf));
  for (const { kind, key, value: theirs, version } of things) {
    const id = idOf({ kind, key });
    const sign = signOf(theirs);
    const before = known.same[id];
    const mine = here.get(id)?.value ?? null;
    const isChanged = signOf(mine) !== (before?.sign ?? DELETED);
    // From now on, this is what both know. Where it is something else here, that is a change for the next time
    same[id] = { version, sign };
    if (signOf(mine) === sign) continue;
    const take = () => (theirs === null ? next.delete(id) : next.set(id, { kind, key, value: theirs }));
    if (!isChanged || mine === null) {
      take();
    } else if (theirs !== null) {
      const both = join(kind, key, mine, theirs);
      if (both !== undefined) {
        next.set(id, { kind, key, value: both });
        continue;
      }
      const other = rename(kind, mine, (key) => next.has(idOf({ kind, key })) || coming.has(idOf({ kind, key })));
      // What has no name was chosen, not made. The first time the account is right, and later the one who has changed it last
      if (other) next.set(idOf({ kind, key: other.key }), { kind, ...other });
      if (other || !before) take();
    }
  }
  const since = Math.max(known.since, ...things.map((it) => it.version));
  return { known: { ...known, since, same }, here: next };
}
