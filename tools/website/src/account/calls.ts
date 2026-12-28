// What the pages ask the server about an account.

import { createServerFn } from "@tanstack/react-start";
import { getRequest } from "@tanstack/react-start/server";
import { signedIn } from "../../server/asked";
import { forget, theAuth, waysInOf, waysIn, whoIs } from "../../server/auth";
import { asked, countOf, sync } from "../../server/kept";
import { everythingOf } from "../../server/mine";
import { recordingsOf } from "../../server/recordings";
import type { Me } from "./me";

/** Never fails: whoever cannot be found out is a visitor. */
export const askMe = createServerFn({ method: "GET" }).handler(async (): Promise<Me> => {
  const user = await whoIs(theAuth, getRequest().headers).catch((error: unknown) => {
    console.error("Who asks could not be found out:", error);
    return null;
  });
  return { user, ways: waysIn() };
});

export const syncThings = createServerFn({ method: "POST" })
  .middleware([signedIn])
  .validator(asked)
  .handler(async ({ data, context: { store, me } }) => JSON.stringify(await sync(store, me.id, data)));

/** What the account page shows. */
export const askAccount = createServerFn({ method: "GET" })
  .middleware([signedIn])
  .handler(async ({ context: { store, me } }) => ({ ...(await countOf(store, me.id)), recordings: (await recordingsOf(store, me.id)).length, ...(await waysInOf(store, me.id)) }));

/** Everything that the website knows of somebody. */
export const askMine = createServerFn({ method: "GET" })
  .middleware([signedIn])
  .handler(async ({ context: { store, me } }) => JSON.stringify(await everythingOf(store, me), null, 2));

export const forgetMe = createServerFn({ method: "POST" })
  .middleware([signedIn])
  .handler(async ({ context: { store, me } }) => forget(store, me.id));
