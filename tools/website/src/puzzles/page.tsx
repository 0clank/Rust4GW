// Puzzle fights: /puzzles and /puzzles/all-alone

import "../site/look.css";
import "../site/lists.css";
import "../shared/style.css";
import "./style.css";
import { useEffect, useState } from "react";
import { Bar } from "../site/bar";
import { follow } from "../site/load";
import { LoadingScreen } from "../site/loading";
import { openedTool } from "../site/needs";
import { linkTo } from "../site/now";
import { whyOf } from "../site/words";
import { useKnown } from "../team-finder/known";
import { askPuzzle, askPuzzles } from "./calls";
import { AllPuzzles } from "./all";
import { OnePuzzle } from "./one";
import { puzzleAt } from "./puzzles";
import type { PuzzlePage, PuzzlesPage } from "./shown";

export function PuzzlesPage({ slug }: { slug: string | null }) {
  const { known, wrong } = useKnown();
  const [all, setAll] = useState<PuzzlesPage | null>(null);
  const [one, setOne] = useState<PuzzlePage | null>(null);
  const [failed, setFailed] = useState("");
  const puzzle = slug === null ? undefined : puzzleAt(slug);
  const isThere = slug === null || puzzle !== undefined;
  useEffect(() => {
    if (!isThere) return;
    const asking = follow("puzzles", async () => {
      if (slug === null) return setAll(await askPuzzles());
      const page = await askPuzzle({ data: { slug } });
      if (!page) throw new Error("This puzzle fight is not there this month.");
      setOne(page);
    });
    asking.catch((error: unknown) => setFailed(whyOf(error)));
  }, []);
  return (
    <>
      <Bar at="puzzles" />
      {!isThere ? (
        <main className="puzzles">
          <p className="empty">
            There is no such puzzle fight. <a href={linkTo("puzzles", null)}>See all of them</a>
          </p>
        </main>
      ) : all ? (
        <AllPuzzles of={all} />
      ) : puzzle && one && known ? (
        <OnePuzzle puzzle={puzzle} page={one} known={known} />
      ) : (
        <LoadingScreen of={openedTool("puzzles")} failed={failed || wrong} />
      )}
    </>
  );
}
