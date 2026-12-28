// Plays runs on the server, as a program of its own that gives way to everything else. It loads the same files as the browser of a visitor,
// from this server, so that a run has to end the same.

import { fork, type ChildProcess } from "node:child_process";
import { constants, setPriority } from "node:os";
import { equip, orderFor } from "../src/build-editor/equipment.ts";
import { run } from "../src/build-editor/program.ts";
import type { Line, Run } from "../src/build-editor/runs.ts";
import type { Team } from "../src/build-editor/team.ts";
import type { PlayAgain } from "./checks.ts";

interface Asked {
  number: number;
  from: string;
  team: Pick<Team, "map" | "farm" | "mode">;
  party: object;
  seed: number;
}
type Told = { number: number; run: Run } | { number: number; error: string };

/** What `dist-server/main.js` has to be started with to be this program. */
export const PLAY = "play";
/** No run takes longer, in milliseconds. */
const LONGEST = 10 * 60_000;
/** It needs a few hundred MB, so it ends when nobody has asked for so long. */
const IDLE = 2 * 60_000;

/** While a run plays, nothing hears that the server has closed a connection. This gives it the time to, so that `fetch` opens a new one. */
const LISTEN = 200;

async function playOne({ from, team, party, seed }: Asked): Promise<Run> {
  await new Promise((done) => setTimeout(done, LISTEN));
  const { equipment } = await equip(team.map, [party], AbortSignal.timeout(60_000), { from });
  let found: Run | null = null;
  const error = await run(equipment, orderFor(team, 0, seed), (text) => {
    if (text.trim() === "") return;
    const line = JSON.parse(text) as Line;
    if (line.is === "run") found = line;
  });
  if (!found) throw new Error(error ?? "The simulation told nothing.");
  return found;
}

/** The program itself. */
export function playForServer(): void {
  setPriority(constants.priority.PRIORITY_LOW);
  process.on("message", (asked: Asked) => {
    const { number } = asked;
    const tell = (told: Told) => process.send!(told);
    playOne(asked).then(
      (run) => tell({ number, run }),
      (error: unknown) => tell({ number, error: error instanceof Error ? error.message : String(error) }),
    );
  });
  // Without its server nobody needs it
  process.on("disconnect", () => process.exit(0));
}

/** Starts it when there is something to play. `script` is the file of this server, and `from` its address. */
export function playerOf(script: string, from: string, partyOf: (team: Team) => object | Promise<object>): PlayAgain {
  let child: ChildProcess | null = null;
  let idle: ReturnType<typeof setTimeout> | undefined;
  let number = 0;
  const end = () => {
    child?.kill("SIGKILL");
    child = null;
  };
  return async (team, seed) => {
    clearTimeout(idle);
    const { map, farm, mode } = team;
    const asked: Asked = { number: ++number, from, team: { map, farm, mode }, party: await partyOf(team), seed };
    const own = (child ??= fork(script, [PLAY], { stdio: ["ignore", "inherit", "inherit", "ipc"] }));
    const { promise, resolve, reject } = Promise.withResolvers<Run>();
    const late = setTimeout(() => reject(new Error("It took too long.")), LONGEST);
    const gone = () => reject(new Error("The program that plays has ended."));
    const hear = (told: Told) => {
      if (told.number !== asked.number) return;
      if ("run" in told) resolve(told.run);
      else reject(new Error(told.error));
    };
    own.on("message", hear).on("exit", gone).on("error", reject);
    own.send(asked, (error) => error && reject(error));
    try {
      return await promise;
    } catch (error) {
      end();
      throw error;
    } finally {
      clearTimeout(late);
      own.off("message", hear).off("exit", gone).off("error", reject);
      idle = setTimeout(end, IDLE);
      idle.unref();
    }
  };
}
