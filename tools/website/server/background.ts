// What the server does without being asked: it plays runs of visitors again, writes down what it has counted, and deletes what is old.

import { answers } from "./answers.ts";
import { wantedNow } from "./boards.ts";
import { check, checksIn, type PlayAgain } from "./checks.ts";
import { tally, writeCounts } from "./counting.ts";
import { beginBot, postToday } from "./discord/here.ts";
import { theGame } from "./game.ts";
import { tidy } from "./leaderboard.ts";
import { playerOf } from "./player.ts";
import { theStore, type Store } from "./store/open.ts";

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
/** For each second that it plays, it rests so many. After a change of the simulation there is a lot to play, but the server has other things to do. */
const REST = 1;

const pause = (time: number) => new Promise<void>((done) => void setTimeout(done, time).unref());

/** Does something again and again. What goes wrong is in the log, and the next time may be better. */
async function every(time: number, work: (store: Store) => Promise<number | void>): Promise<never> {
  for (;;) {
    let next: number | void = undefined;
    try {
      const store = await theStore();
      if (store) next = await work(store);
    } catch (error) {
      console.error(error);
    }
    await pause(next ?? time);
  }
}

/** Checks one run, and says how long to wait before the next one. */
function checking(play: PlayAgain): (store: Store) => Promise<number | void> {
  /** What could not be played would fail again. */
  const failed = new Set<string>();
  return async (store) => {
    const [game, version] = await Promise.all([theGame(), answers().version()]);
    const nameOf = ({ sum }: Awaited<ReturnType<typeof checksIn>>[number]) => [version, sum.place, sum.mode, sum.teamId].join(" ");
    const one = (await checksIn(store, version, await wantedNow(store))).find((it) => !failed.has(nameOf(it)));
    if (!one) return;
    const began = performance.now();
    const result = await check(store, game, version, one, play);
    if (result === "failed" || result === "nothing") failed.add(nameOf(one));
    tally(`check ${result}`);
    return REST * (performance.now() - began);
  };
}

/** `script` is the program of this server, and `port` where it answers. */
export function begin({ script, port }: { script: string; port: number }): void {
  const play = playerOf(script, `http://127.0.0.1:${port}`, async (team) => (await theGame()).partyFile(team));
  void every(MINUTE, checking(play));
  void every(MINUTE, writeCounts);
  void every(10 * MINUTE, beginBot);
  void every(10 * MINUTE, postToday);
  void every(HOUR, async (store) => tidy(store, await answers().version(), await wantedNow(store)));
}
