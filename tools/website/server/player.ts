// Plays runs on the server, as a program of its own that gives way to everything else. It loads the same files as the browser of a visitor,
// from this server, so that a run has to end the same.

import { fork, type ChildProcess } from "node:child_process";
import { constants, setPriority } from "node:os";
import { equip, orderIn } from "../src/build-editor/equipment.ts";
import { run } from "../src/build-editor/program.ts";
import type { Line, Run } from "../src/build-editor/runs.ts";
import type { Team } from "../src/build-editor/team.ts";
import type { Setting } from "../src/contest/contest.ts";
import { asItKnows } from "../src/contest/older.ts";
import type { PlayAgain } from "./checks.ts";
import type { PlayIn } from "./contests.ts";

interface Asked {
  number: number;
  from: string;
  setting: Pick<Setting, "map" | "farm" | "mode" | "bot" | "options"> & { frozen: string | null };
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

async function playOne({ from, setting, party, seed }: Asked): Promise<Run> {
  await new Promise((done) => setTimeout(done, LISTEN));
  const { map, bot, frozen } = setting;
  const { equipment } = await equip(map, [party], AbortSignal.timeout(60_000), { from, frozen, bot: bot ?? undefined });
  let found: Run | null = null;
  const error = await run(equipment, orderIn(setting, 0, seed), (text) => {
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
    const played = asked.setting.frozen === null ? playOne(asked) : asItKnows(asked.party, (party) => playOne({ ...asked, party }));
    played.then(
      (run) => tell({ number, run }),
      (error: unknown) => tell({ number, error: error instanceof Error ? error.message : String(error) }),
    );
  });
  // Without its server nobody needs it
  process.on("disconnect", () => process.exit(0));
}

export interface ServerPlayer {
  /** A run of a visitor, with the simulation of today. */
  again: PlayAgain;
  /** A run of a contest, with the simulation that is kept for it. */
  inContest: PlayIn;
}

/** Starts it when there is something to play. `script` is the file of this server, and `from` its address. */
export function playerOf(script: string, from: string, partyOf: (team: Team) => object | Promise<object>): ServerPlayer {
  let child: ChildProcess | null = null;
  let idle: ReturnType<typeof setTimeout> | undefined;
  let number = 0;
  const end = () => {
    child?.kill("SIGKILL");
    child = null;
  };
  const play = async (wanted: Omit<Asked, "number" | "from">): Promise<Run> => {
    clearTimeout(idle);
    const asked: Asked = { number: ++number, from, ...wanted };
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
  return {
    again: async (team, seed) => {
      const { map, farm, mode } = team;
      return play({ setting: { map, farm, mode, bot: null, options: [], frozen: null }, party: await partyOf(team), seed });
    },
    inContest: async ({ map, farm, mode, bot, options, frozen }, party, seed) => play({ setting: { map, farm, mode, bot, options, frozen }, party, seed }),
  };
}
