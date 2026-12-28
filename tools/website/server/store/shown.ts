import { and, eq, sql } from "drizzle-orm";
import { shared, user } from "./tables.ts";

/** What an admin hides, and all of somebody who is blocked, is only there for them and for admins. For a query that has `user` too. */
export const isShown = and(eq(shared.isHidden, false), sql`${user.banned} is not true`);
