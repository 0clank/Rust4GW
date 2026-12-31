// What the page of the day asks the server.

import { createServerFn } from "@tanstack/react-start";
import { z } from "zod";
import { KNOWS } from "../../server/knows";
import { todayOf } from "../../server/today";
import { isDay } from "./rotation";
import type { Today } from "./today";

export const askToday = createServerFn({ method: "GET" })
  .validator(z.object({ day: z.string().refine(isDay) }))
  .handler(({ data: { day } }): Promise<Today> => todayOf(KNOWS, day));
