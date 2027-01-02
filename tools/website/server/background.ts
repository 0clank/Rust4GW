// What the server does without being asked: it plays runs of visitors again, writes down what it has counted, and deletes what is old.

import { answers } from "./answers.ts";
import { wantedNow } from "./boards.ts";
import { check, checksIn } from "./checks.ts";
import { tally, writeCounts } from "./counting.ts";
import { beginBot, postToday } from "./discord/here.ts";
import { theGame } from "./game.ts";
import { giveOurs } from "./given.ts";
import { KNOWS } from "./knows.ts";
import { beginContests, playForContests } from "./kinds.ts";
import { tidy } from "./leaderboard.ts";
import { giveCollections } from "./our-collections.ts";
import { playerOf, type ServerPlayer } from "./player.ts";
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
function checking({ again, inContest }: ServerPlayer): (store: Store) => Promise<number | void> {
  /** What could not be played would fail again. */
  const failed = new Set<string>();
  const failedEntries = new Set<string>();
  return async (store) => {
    // People wait for contests, and they have few runs
    const beganContest = performance.now();
    const played = await playForContests(store, inContest, failedEntries);
    if (played !== null) {
      tally(`contest ${played}`);
      return REST * (performance.now() - beganContest);
    }
    const [game, version] = await Promise.all([theGame(), answers().version()]);
    const nameOf = ({ sum }: Awaited<ReturnType<typeof checksIn>>[number]) => [version, sum.place, sum.mode, sum.teamId].join(" ");
    const one = (await checksIn(store, version, await wantedNow(store))).find((it) => !failed.has(nameOf(it)));
    if (!one) return;
    const began = performance.now();
    const result = await check(store, game, version, one, again);
    if (result === "failed" || result === "nothing") failed.add(nameOf(one));
    tally(`check ${result}`);
    return REST * (performance.now() - began);
  };
}

/** `script` is the program of this server, and `port` where it answers. */
export function begin({ script, port }: { script: string; port: number }): void {
  const play = playerOf(script, `http://127.0.0.1:${port}`, async (team) => (await theGame()).partyFile(team));
  void every(10 * MINUTE, async (store) => {
    await giveOurs(store);
    await giveCollections(store, KNOWS);
  });
  void every(MINUTE, checking(play));
  void every(MINUTE, async (store) => beginContests(store, { version: answers().version, file: answers().packed }, await theGame()));
  void every(MINUTE, writeCounts);
  void every(10 * MINUTE, beginBot);
  void every(10 * MINUTE, postToday);
  void every(HOUR, async (store) => tidy(store, await answers().version(), await wantedNow(store)));
}
