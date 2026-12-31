// What the page asks the server about the films that it has kept. The films themselves go through server/films-here.ts

import { createServerFn } from "@tanstack/react-start";
import { z } from "zod";
import { onlyAdmins } from "../../server/asked";
import { allFilms, dropFilm } from "../../server/films";

export const askFilms = createServerFn({ method: "GET" })
  .middleware([onlyAdmins])
  .handler(({ context: { store } }) => allFilms(store));

export const dropThisFilm = createServerFn({ method: "POST" })
  .middleware([onlyAdmins])
  .validator(z.object({ id: z.string().max(40) }))
  .handler(({ data: { id }, context: { store } }) => dropFilm(store, id));
