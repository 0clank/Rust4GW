// Everything that the website knows of somebody, for the button "Download all of my data".

import { eq } from "drizzle-orm";
import type { Who } from "./auth.ts";
import { allOf } from "./kept.ts";
import { recordingsOf } from "./recordings.ts";
import type { Store } from "./store/open.ts";
import { comment, commentReport, rating, report, shared } from "./store/tables.ts";

export async function everythingOf(store: Store, me: Who) {
  const [kept, sharing, stars, reports, comments, commentReports, recordings] = await Promise.all([
    allOf(store, me.id),
    store
      .select({ id: shared.id, kind: shared.kind, name: shared.name, note: shared.note, content: shared.content, map: shared.map, mode: shared.mode, copies: shared.copies, isHidden: shared.isHidden, createdAt: shared.createdAt, changedAt: shared.changedAt })
      .from(shared)
      .where(eq(shared.userId, me.id)),
    store.select({ of: rating.sharedId, stars: rating.stars }).from(rating).where(eq(rating.userId, me.id)),
    store.select({ of: report.sharedId, why: report.why, at: report.createdAt }).from(report).where(eq(report.userId, me.id)),
    store
      .select({ id: comment.id, of: comment.sharedId, team: comment.teamId, place: comment.place, map: comment.map, mode: comment.mode, worked: comment.worked, words: comment.words, isHidden: comment.isHidden, changedAt: comment.changedAt })
      .from(comment)
      .where(eq(comment.userId, me.id)),
    store.select({ of: commentReport.commentId, at: commentReport.createdAt }).from(commentReport).where(eq(commentReport.userId, me.id)),
    recordingsOf(store, me.id),
  ]);
  return { account: me, kept, shared: sharing, stars, reports, comments, commentReports, recordings };
}
