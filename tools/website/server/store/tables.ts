// What the website stores. After a change, `npm run migration` writes the step from the last state into the folder `migrations`.

import { bigint, boolean, index, jsonb, pgTable, primaryKey, text, timestamp } from "drizzle-orm/pg-core";

const time = (name: string) => timestamp(name, { withTimezone: true });

// The first four belong to Better Auth, which gives them their names and columns: https://www.better-auth.com/docs/concepts/database

export const user = pgTable("user", {
  id: text("id").primaryKey(),
  name: text("name").notNull(),
  /** Made up for those who sign in with Discord: server/auth.ts */
  email: text("email").notNull().unique(),
  emailVerified: boolean("email_verified").default(false).notNull(),
  image: text("image"),
  createdAt: time("created_at").defaultNow().notNull(),
  updatedAt: time("updated_at").defaultNow().notNull(),
  /** `admin` or `user` */
  role: text("role"),
  /** Blocked by an admin. */
  banned: boolean("banned").default(false),
  banReason: text("ban_reason"),
  banExpires: time("ban_expires"),
});

const ofUser = () =>
  text("user_id")
    .notNull()
    .references(() => user.id, { onDelete: "cascade" });

export const session = pgTable(
  "session",
  {
    id: text("id").primaryKey(),
    expiresAt: time("expires_at").notNull(),
    token: text("token").notNull().unique(),
    createdAt: time("created_at").defaultNow().notNull(),
    updatedAt: time("updated_at").defaultNow().notNull(),
    /** Always empty, and so is the next one. */
    ipAddress: text("ip_address"),
    userAgent: text("user_agent"),
    userId: ofUser(),
    /** Not used: nobody can become somebody else. */
    impersonatedBy: text("impersonated_by"),
  },
  (it) => [index("session_of_user").on(it.userId)],
);

export const account = pgTable(
  "account",
  {
    id: text("id").primaryKey(),
    /** The number of the user at Discord, or that of `user` for an email with a password. */
    accountId: text("account_id").notNull(),
    providerId: text("provider_id").notNull(),
    userId: ofUser(),
    /** Always empty, and so are the next five: nothing is asked of Discord after somebody has signed in. */
    accessToken: text("access_token"),
    refreshToken: text("refresh_token"),
    idToken: text("id_token"),
    accessTokenExpiresAt: time("access_token_expires_at"),
    refreshTokenExpiresAt: time("refresh_token_expires_at"),
    scope: text("scope"),
    /** Better Auth only stores what scrypt makes of it. */
    password: text("password"),
    createdAt: time("created_at").defaultNow().notNull(),
    updatedAt: time("updated_at").defaultNow().notNull(),
  },
  (it) => [index("account_of_user").on(it.userId)],
);

export const verification = pgTable(
  "verification",
  {
    id: text("id").primaryKey(),
    identifier: text("identifier").notNull(),
    value: text("value").notNull(),
    expiresAt: time("expires_at").notNull(),
    createdAt: time("created_at").defaultNow().notNull(),
    updatedAt: time("updated_at").defaultNow().notNull(),
  },
  (it) => [index("verification_identifier").on(it.identifier)],
);

/** What somebody keeps on all of their devices: teams, ways, and what they have. */
export const kept = pgTable(
  "kept",
  {
    userId: ofUser(),
    /** Such as `team`: src/account/things.ts */
    kind: text("kind").notNull(),
    key: text("key").notNull(),
    /** `null` once it is deleted, so that the other devices hear of it. */
    value: jsonb("value"),
    /** Goes up with each change of this user, so that a device can ask for what is new. */
    version: bigint("version", { mode: "number" }).notNull(),
    changedAt: time("changed_at").defaultNow().notNull(),
  },
  (it) => [primaryKey({ columns: [it.userId, it.kind, it.key] }), index("kept_version").on(it.userId, it.version)],
);
