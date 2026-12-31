// The films that are still on this server: src/routes/api/films. Each request is asked who sends it, so a link to one opens only for whom
// src/cinema/film.ts allows it.

import { mayOpenKept } from "../src/cinema/film.ts";
import { theAuth, whoIs } from "./auth.ts";
import { openFilm } from "./films.ts";
import { theStore } from "./store/open.ts";

const say = (status: number, why: string) => Response.json({ error: why }, { status, headers: { "cache-control": "private, no-store" } });

export async function getFilm(request: Request, id: string): Promise<Response> {
  const store = await theStore();
  if (!store) return say(503, "The database does not answer. Try again in a minute.");
  // Asked before anything else is read, so that nobody learns whether there is such a film
  const me = await whoIs(theAuth, request.headers);
  if (!mayOpenKept(me)) return me ? say(403, "Only admins can open this film.") : say(401, "Sign in as an admin to open this film.");
  const file = await openFilm(store, id);
  if (!file) return say(404, "There is no such film. Maybe it was deleted.");
  return new Response(file.body, {
    headers: { "content-type": "application/json", "content-encoding": "gzip", "content-length": String(file.size), "cache-control": "private, no-store" },
  });
}
