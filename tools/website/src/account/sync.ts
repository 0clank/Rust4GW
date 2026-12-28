// Keeps this browser and the account the same, as long as somebody is signed in.

import { arrive, hearKept, keep, readKept } from "../site/kept";
import { syncThings } from "./calls";
import { changesOf, nothingKnown, takenIn, type Known } from "./merge";
import { join, readHere, rename, SHELVES, writeHere } from "./shelves";
import type { Answered, Asked } from "./things";

/** What this browser knows of the account. */
const KNOWN = "account.known";
/** So long nothing may change before it is sent, in milliseconds, so that a list of elites is sent once and not for each tick. */
const CALM = 1_500;
/** A page that is looked at again asks what is new, if it has not for so long. */
const OLD = 30_000;
/** What two devices change at the same time takes more than one round. */
const MOST_ROUNDS = 5;

type Send = (asked: Asked) => Promise<Answered>;
const send: Send = async (asked) => JSON.parse(await syncThings({ data: asked })) as Answered;

function readKnown(user: string): Known {
  const known = readKept(KNOWN) as Known | null;
  return known?.user === user && typeof known.since === "number" && known.same ? known : nothingKnown(user);
}

/** One round after the other, until both have the same. */
export async function syncOnce(user: string, by: Send = send): Promise<void> {
  let isAsked = false;
  for (let round = 0; round < MOST_ROUNDS; round++) {
    const known = readKnown(user);
    const put = changesOf(known, readHere(readKept));
    if (isAsked && put.length === 0) return;
    const { things, isBehind } = await by({ since: known.since, put });
    isAsked = !isBehind;
    if (isBehind) {
      keep(KNOWN, nothingKnown(user));
      continue;
    }
    // The page may have changed something in the meantime
    const here = readHere(readKept);
    const next = takenIn(known, here, things, { join, rename });
    writeHere(here, next.here, readKept, arrive);
    keep(KNOWN, next.known);
  }
}

let failed = "";
let at: Date | null = null;
const watchers = new Set<() => void>();
/** For the account page. */
export const watchSync = (watch: () => void) => {
  watchers.add(watch);
  return () => void watchers.delete(watch);
};
export const lastSync = () => ({ at, failed });

let running: Promise<void> | null = null;
/** Not two at a time, also not in two tabs. */
export function syncNow(user: string): Promise<void> {
  return (running ??= navigator.locks
    .request("account.sync", () => syncOnce(user))
    .then(
      () => {
        at = new Date();
        failed = "";
      },
      (error: unknown) => {
        failed = error instanceof Error ? error.message : String(error);
      },
    )
    .then(() => {
      running = null;
      for (const watch of watchers) watch();
    }));
}

export function keepInSync(user: string) {
  let timer = 0;
  const soon = () => {
    clearTimeout(timer);
    timer = window.setTimeout(() => void syncNow(user), CALM);
  };
  hearKept((key) => void (SHELVES.includes(key) && soon()));
  document.addEventListener("visibilitychange", () => {
    // Whoever takes up another device wants to go on there
    if (document.hidden) {
      clearTimeout(timer);
      if (changesOf(readKnown(user), readHere(readKept)).length > 0) void syncNow(user);
    } else if (!at || Date.now() - at.getTime() > OLD) void syncNow(user);
  });
  addEventListener("online", soon);
  void syncNow(user);
}

/** What belongs to the account goes from this browser. It stays in the account. */
export function clearHere() {
  for (const shelf of [...SHELVES, KNOWN]) localStorage.removeItem(shelf);
}
