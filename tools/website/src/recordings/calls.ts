// What the pages ask the server about recordings. The files themselves go through server/recordings-here.ts

import { createServerFn } from "@tanstack/react-start";
import { z } from "zod";
import { onlyAdmins, signedIn } from "../../server/asked";
import { allRecordings, dropRecording, marking, markRecording, recordingsOf } from "../../server/recordings";

export const askRecordings = createServerFn({ method: "GET" })
  .middleware([signedIn])
  .handler(({ context: { store, me } }) => recordingsOf(store, me.id));

export const dropThisRecording = createServerFn({ method: "POST" })
  .middleware([signedIn])
  .validator(z.object({ id: z.string().max(40) }))
  .handler(({ data: { id }, context: { store, me } }) => dropRecording(store, me, id));

export const askAllRecordings = createServerFn({ method: "GET" })
  .middleware([onlyAdmins])
  .handler(({ context: { store } }) => allRecordings(store));

export const markThisRecording = createServerFn({ method: "POST" })
  .middleware([onlyAdmins])
  .validator(marking)
  .handler(({ data, context: { store } }) => markRecording(store, data));
