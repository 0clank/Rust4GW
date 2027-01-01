// What the pages of the puzzle fights ask the server. To enter one is in src/contest/calls.ts.

import { createServerFn } from "@tanstack/react-start";
import { getRequest } from "@tanstack/react-start/server";
import { z } from "zod";
import { withStore } from "../../server/asked";
import { theAuth, whoIs } from "../../server/auth";
import { KNOWS } from "../../server/knows";
import { puzzlePage, puzzlesPage } from "../../server/puzzles";
import type { PuzzlePage, PuzzlesPage } from "./shown";

const me = async () => (await whoIs(theAuth, getRequest().headers))?.id ?? null;

export const askPuzzles = createServerFn({ method: "GET" })
  .middleware([withStore])
  .handler(async ({ context: { store } }): Promise<PuzzlesPage> => puzzlesPage(store, KNOWS, await me()));

export const askPuzzle = createServerFn({ method: "GET" })
  .middleware([withStore])
  .validator(z.object({ slug: z.string().max(60) }))
  .handler(async ({ data: { slug }, context: { store } }): Promise<PuzzlePage | null> => puzzlePage(store, KNOWS, slug, await me()));
