// Films on this server: src/routes/api/films. Each request is asked who sends it, so a link to a film opens only for whom
// src/cinema/film.ts allows it.

import { mayMake, mayWatch } from "../src/cinema/film.ts";
import { answers } from "./answers.ts";
import { theAuth, whoIs, type Who } from "./auth.ts";
import { answerPacked } from "./browser.ts";
import { keepFilm, openFilm } from "./films.ts";
import { Limit } from "./limits.ts";
import { NotTaken } from "./recordings.ts";
import { theStore, type Store } from "./store/open.ts";

const say = (status: number, why: string) => Response.json({ error: why }, { status, headers: { "cache-control": "private, no-store" } });

/** `may` is asked before anything else is read, so that nobody learns whether there is such a film. */
async function allowed(request: Request, may: (who: Who | null) => boolean, answer: (store: Store, me: Who | null) => Promise<Response>): Promise<Response> {
  const store = await theStore();
  if (!store) return say(503, "The database does not answer. Try again in a minute.");
  const me = await whoIs(theAuth, request.headers);
  if (!may(me)) return me ? say(403, "Only admins can do this.") : say(401, "Sign in as an admin to see this.");
  return answer(store, me);
}

const sendings = new Limit(60, 60);

/** The body is the film, packed with gzip. */
export const sendFilm = (request: Request) =>
  allowed(request, mayMake, async (store, me) => {
    if (!me) return say(401, "Sign in to keep a film.");
    if (!sendings.allows(me.id)) return say(429, "That was too often. Wait an hour.");
    try {
      return Response.json(await keepFilm(store, me.id, request.body));
    } catch (error) {
      if (error instanceof NotTaken) return say(error.status, error.message);
      throw error;
    }
  });

export const getFilm = (request: Request, id: string) =>
  allowed(request, mayWatch, async (store) => {
    const file = await openFilm(store, id);
    if (!file) return say(404, "There is no such film. Maybe it was deleted.");
    return new Response(file.body, {
      headers: { "content-type": "application/json", "content-encoding": "gzip", "content-length": String(file.size), "cache-control": "private, no-store" },
    });
  });

export const getStage = (request: Request, map: string) =>
  allowed(request, mayWatch, async () => {
    const file = /^\d{1,6}$/.test(map) ? await answers().stage(Number(map)) : null;
    if (!file) return say(404, "Nobody knows the ground of this map.");
    const answer = answerPacked(file, request);
    answer.headers.set("cache-control", "private, no-cache");
    return answer;
  });
