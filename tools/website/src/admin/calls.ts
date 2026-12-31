// What the dashboard asks the server. Except for the first one, only admins get an answer.

import { createServerFn } from "@tanstack/react-start";
import { getRequest } from "@tanstack/react-start/server";
import { z } from "zod";
import { changeUser, changing, isAdminCode, judge, judging, listReported, listUsers, makeAdmin, overview, searched } from "../../server/admin";
import { answers } from "../../server/answers";
import { onlyAdmins, signedIn } from "../../server/asked";
import { linkForPassword, waysIn } from "../../server/auth";
import { wantedNow } from "../../server/boards";
import { judgeCollection } from "../../server/collections";
import { judgeComment, listReportedComments } from "../../server/comments";
import { problemOfPost, stateOfBot } from "../../server/discord/here";
import { Limit } from "../../server/limits";
import { refuse } from "../../server/refuse";
import { visitor } from "../../server/visitor";
import { SPANS } from "./admin";

const tries = new Limit(10, 60);
/** Whoever can read the code in Coolify is an admin. */
export const becomeAdmin = createServerFn({ method: "POST" })
  .middleware([signedIn])
  .validator(z.object({ code: z.string().max(200) }))
  .handler(async ({ data: { code }, context: { store, me } }) => {
    if (!tries.allows(visitor())) refuse(429, "That was too often. Wait an hour.");
    if (!isAdminCode(code)) refuse(403, "This is not the code.");
    await makeAdmin(store, me.id);
  });

/** Where docker-compose.yaml puts the copies of the database. */
const BACKUPS = "/backups";

const asking = createServerFn({ method: "GET" }).middleware([onlyAdmins]);
const doing = createServerFn({ method: "POST" }).middleware([onlyAdmins]);

export const askOverview = asking
  .validator(z.object({ days: z.literal(SPANS) }))
  .handler(async ({ data: { days }, context: { store } }) => {
    const { discord, mail } = waysIn();
    return overview(store, days, { version: await answers().version(), wanted: await wantedNow(store), backups: BACKUPS, has: { discord, mail, contact: !!process.env.CONTACT, bot: stateOfBot(), post: problemOfPost() } });
  });

export const askUsers = asking.validator(searched).handler(({ data, context: { store } }) => listUsers(store, data));
export const askReported = asking.handler(({ context: { store } }) => listReported(store));
export const askReportedComments = asking.handler(({ context: { store } }) => listReportedComments(store));
export const judgeThisCollection = doing.validator(judging).handler(({ data, context: { store } }) => judgeCollection(store, data));
export const judgeThisComment = doing.validator(judging).handler(({ data, context: { store } }) => judgeComment(store, data));
export const changeThisUser = doing.validator(changing).handler(({ data, context: { store, me } }) => changeUser(store, me.id, data));
export const judgeThis = doing.validator(judging).handler(({ data, context: { store } }) => judge(store, data));
export const askPasswordLink = doing
  .validator(z.object({ id: z.string().max(60) }))
  .handler(({ data: { id }, context: { auth } }) => linkForPassword(auth, id, new URL(getRequest().url).origin));
