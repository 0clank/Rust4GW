// Files of recordings on this server: src/routes/api/recordings. The pages ask for everything else in src/recordings/calls.ts

import { MOST_PACKED } from "../src/recordings/recordings.ts";
import { theAuth, whoIs, type Who } from "./auth.ts";
import { Limit } from "./limits.ts";
import { keepRecording, NotTaken, openRecording } from "./recordings.ts";
import { theStore, type Store } from "./store/open.ts";

const say = (status: number, why: string) => Response.json({ error: why }, { status });

async function signedIn(request: Request, answer: (store: Store, me: Who) => Promise<Response>): Promise<Response> {
  const store = await theStore();
  if (!store) return say(503, "The database does not answer. Try again in a minute.");
  const me = await whoIs(theAuth, request.headers);
  return me ? answer(store, me) : say(401, "You are not signed in any more.");
}

const sendings = new Limit(40, 60);

/** The body is the file, packed with gzip. */
export const sendRecording = (request: Request) =>
  signedIn(request, async (store, me) => {
    if (!sendings.allows(me.id)) return say(429, "That was too often. Wait an hour.");
    if (Number(request.headers.get("content-length")) > MOST_PACKED) return say(413, "The file is too large.");
    try {
      return Response.json(await keepRecording(store, me.id, { name: new URL(request.url).searchParams.get("name") ?? "", body: request.body }));
    } catch (error) {
      if (error instanceof NotTaken) return say(error.status, error.message);
      throw error;
    }
  });

/** The browser unpacks it while it saves it. */
export const getRecording = (request: Request, id: string) =>
  signedIn(request, async (store, me) => {
    const file = await openRecording(store, me, id);
    if (!file) return say(404, "There is no such recording.");
    return new Response(file.body, {
      headers: {
        "content-type": "application/x-ndjson",
        "content-encoding": "gzip",
        "content-length": String(file.size),
        "content-disposition": `attachment; filename*=UTF-8''${encodeURIComponent(file.name)}`,
        "cache-control": "private, no-store",
      },
    });
  });
