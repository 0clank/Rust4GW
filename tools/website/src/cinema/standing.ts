// How far each of two teams is that play against each other, at any moment of their films.

import type { Run } from "../build-editor/runs";

export interface Standing {
  killed: number;
  /** All foes that have to die. `null` in a mission, where nobody has to kill them all. */
  of: number | null;
  /** Of the party. */
  deaths: number;
}

/** `now` is in milliseconds since the start. */
export function standingAt({ foes, details, members, mission, killed, left }: Run, now: number): Standing {
  const isMember = (id: number) => id >= 1 && id <= members.length;
  return {
    killed: Math.min(killed, foes.filter((it) => !it.aside && it.died !== null && it.died <= now).length),
    of: mission ? null : killed + left,
    deaths: details.died.filter(([t, who]) => t <= now && isMember(who)).length,
  };
}
