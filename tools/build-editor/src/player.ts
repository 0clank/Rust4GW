// Plays runs in the browser, beside the page. The program has no thread of its own, so the page starts one of these for each run that plays
// at the same time. The first message to it is the equipment.

import { run, type Equipment } from "./program";

/** Each later message: what `mcp simulate` is told. */
export type Order = string[];
/** A line that the program printed, or how it ended: with its error, or `null`. */
export type Told = { line: string } | { error: string | null };

let equipment: Equipment | null = null;

const tell = (told: Told) => postMessage(told);

addEventListener("message", ({ data }: MessageEvent<Equipment | Order>) => {
  if (!Array.isArray(data)) {
    equipment = data;
    return;
  }
  if (!equipment) return tell({ error: "The simulation got no files." });
  run(equipment, data, (line) => tell({ line })).then(
    (error) => tell({ error }),
    (error: unknown) => tell({ error: error instanceof Error ? error.message : String(error) }),
  );
});
