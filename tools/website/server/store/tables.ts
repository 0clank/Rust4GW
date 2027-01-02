// What the website stores. After a change, `npm run migration` writes the step from the last state into the folder `migrations`.

import { bigint, boolean, customType, foreignKey, index, integer, jsonb, pgTable, primaryKey, smallint, text, timestamp, uniqueIndex } from "drizzle-orm/pg-core";
import type { Checkable, Game } from "../../src/contest/stored.ts";
import type { Visit } from "../../src/recordings/recordings.ts";

const time = (name: string) => timestamp(name, { withTimezone: true });
const bytes = customType<{ data: Uint8Array }>({ dataType: () => "bytea" });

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

/** What somebody shows to everybody: a team, a way, or a build for one character. */
export const shared = pgTable(
  "shared",
  {
    /** The part of its address. */
    id: text("id").primaryKey(),
    userId: ofUser(),
    /** src/shared/shared.ts */
    kind: text("kind").notNull(),
    name: text("name").notNull(),
    note: text("note").notNull(),
    /** As the build editor or the route planner reads it. */
    content: jsonb("content").notNull(),
    /** 0 for a build, and for a team that is for any map. */
    map: integer("map").notNull(),
    mode: text("mode").notNull(),
    /** Of all members, the player first. */
    classes: text("classes").array().notNull(),
    /** What `teamIn` of server/leaderboard.ts calls the team, so that a leaderboard can say whose it is. */
    teamId: text("team_id"),
    /** So many have opened it to use it. */
    copies: integer("copies").default(0).notNull(),
    /** An admin has taken it away. Then only the owner still sees it. */
    isHidden: boolean("is_hidden").default(false).notNull(),
    createdAt: time("created_at").defaultNow().notNull(),
    changedAt: time("changed_at").defaultNow().notNull(),
  },
  // Who shares it again under the same name changes it
  (it) => [uniqueIndex("shared_name").on(it.userId, it.kind, it.map, it.name), index("shared_team").on(it.teamId)],
);

/** What the website has shared by itself, under the account of ours: server/given.ts. It is never shared a second time. */
export const given = pgTable("given", {
  /** Such as `hero panic-hero`: its kind and its address. `account` is the account itself. */
  key: text("key").primaryKey(),
  /** Of what was in it, so that only what is different in a new version of the website is changed. */
  hash: text("hash").notNull(),
  /** When that was. If the row itself says something else, somebody has changed it, and it stays like that. */
  at: time("at").notNull(),
});

const ofShared = () =>
  text("shared_id")
    .notNull()
    .references(() => shared.id, { onDelete: "cascade" });

export const rating = pgTable(
  "rating",
  {
    sharedId: ofShared(),
    userId: ofUser(),
    /** 1 to 5 */
    stars: smallint("stars").notNull(),
  },
  (it) => [primaryKey({ columns: [it.sharedId, it.userId] }), index("rating_of_user").on(it.userId)],
);

/** Somebody thinks that an admin should look at this. */
export const report = pgTable(
  "report",
  {
    sharedId: ofShared(),
    userId: ofUser(),
    why: text("why").notNull(),
    createdAt: time("created_at").defaultNow().notNull(),
  },
  (it) => [primaryKey({ columns: [it.sharedId, it.userId] }), index("report_of_user").on(it.userId)],
);

/** Whether a team worked for somebody in the game, in one place, and what they say about it. */
export const comment = pgTable(
  "comment",
  {
    id: text("id").primaryKey(),
    userId: ofUser(),
    /** What `idOfTeam` of server/leaderboard.ts calls the team. */
    teamId: text("team_id").notNull(),
    /** Whose page it was written on, and the key of a known team. With them it is found again after the team has changed. */
    sharedId: text("shared_id").references(() => shared.id, { onDelete: "cascade" }),
    known: text("known"),
    /** The name of a farm, or the number of the map. */
    place: text("place").notNull(),
    map: integer("map").notNull(),
    mode: text("mode").notNull(),
    worked: boolean("worked").notNull(),
    /** Empty for those who only say whether it worked. */
    words: text("words").notNull(),
    /** An admin has taken it away. Then only who wrote it still sees it. */
    isHidden: boolean("is_hidden").default(false).notNull(),
    changedAt: time("changed_at").defaultNow().notNull(),
  },
  (it) => [uniqueIndex("comment_once").on(it.userId, it.teamId, it.place, it.mode), index("comment_team").on(it.teamId), index("comment_shared").on(it.sharedId)],
);

/** Somebody thinks that an admin should look at this comment. */
export const commentReport = pgTable(
  "comment_report",
  {
    commentId: text("comment_id")
      .notNull()
      .references(() => comment.id, { onDelete: "cascade" }),
    userId: ofUser(),
    createdAt: time("created_at").defaultNow().notNull(),
  },
  (it) => [primaryKey({ columns: [it.commentId, it.userId] }), index("comment_report_of_user").on(it.userId)],
);

/** Several teams together in one list that everybody can see, such as "Cheap teams for beginners". */
export const collection = pgTable(
  "collection",
  {
    /** The part of its address. */
    id: text("id").primaryKey(),
    userId: ofUser(),
    name: text("name").notNull(),
    note: text("note").notNull(),
    /** An admin has taken it away. Then only the owner still sees it. */
    isHidden: boolean("is_hidden").default(false).notNull(),
    createdAt: time("created_at").defaultNow().notNull(),
    changedAt: time("changed_at").defaultNow().notNull(),
  },
  (it) => [index("collection_of_user").on(it.userId)],
);

const ofCollection = () =>
  text("collection_id")
    .notNull()
    .references(() => collection.id, { onDelete: "cascade" });

export const collectionTeam = pgTable(
  "collection_team",
  {
    id: text("id").primaryKey(),
    collectionId: ofCollection(),
    /** One that somebody shares. It is gone from here once they take it back. */
    sharedId: text("shared_id").references(() => shared.id, { onDelete: "cascade" }),
    /** One of a leaderboard: what `idOfTeam` calls it. A leaderboard forgets teams, so all of it is in `content`, as the build editor reads it. */
    testedId: text("tested_id"),
    content: jsonb("content"),
    /** What it did there, in the collections that come with the website: server/our-collections.ts */
    result: jsonb("result"),
    /** The first one has the lowest number. */
    place: integer("place").notNull(),
    /** Of whoever has made the collection. */
    note: text("note").notNull(),
  },
  (it) => [uniqueIndex("collection_team_shared").on(it.collectionId, it.sharedId), index("collection_with_shared").on(it.sharedId)],
);

/** Somebody wants to find it again. */
export const collectionSaved = pgTable(
  "collection_saved",
  { collectionId: ofCollection(), userId: ofUser() },
  (it) => [primaryKey({ columns: [it.collectionId, it.userId] }), index("collection_saved_by").on(it.userId)],
);

/** The same as `report`, for a collection. */
export const collectionReport = pgTable(
  "collection_report",
  {
    collectionId: ofCollection(),
    userId: ofUser(),
    why: text("why").notNull(),
    createdAt: time("created_at").defaultNow().notNull(),
  },
  (it) => [primaryKey({ columns: [it.collectionId, it.userId] }), index("collection_report_of_user").on(it.userId)],
);

/** A team that visitors have simulated, without any name. */
export const tested = pgTable("tested", {
  /** Made of how it plays, so that the same team is only here once. */
  id: text("id").primaryKey(),
  content: jsonb("content").notNull(),
  /** It uses consumables or summoning stones. */
  isHelped: boolean("is_helped").notNull(),
  /** How many are in it, with the player. */
  people: smallint("people").notNull(),
  createdAt: time("created_at").defaultNow().notNull(),
});

/** One run of such a team. */
export const run = pgTable(
  "run",
  {
    /** The name of a farm, or the number of a map. */
    place: text("place").notNull(),
    mode: text("mode").notNull(),
    /** Of the simulation: server/version.ts */
    version: text("version").notNull(),
    teamId: text("team_id")
      .notNull()
      .references(() => tested.id, { onDelete: "cascade" }),
    seed: integer("seed").notNull(),
    isCleared: boolean("is_cleared").notNull(),
    seconds: integer("seconds").notNull(),
    deaths: integer("deaths").notNull(),
    /** Foes. */
    leftOver: integer("left_over").notNull(),
    /** The server has played it as well, and it ended like this. */
    isChecked: boolean("is_checked").default(false).notNull(),
    /** A name that is made up for each visitor and forgotten after some hours, to throw away what somebody has invented. `null` is the server. */
    sender: text("sender"),
    at: time("at").defaultNow().notNull(),
  },
  (it) => [primaryKey({ columns: [it.place, it.mode, it.version, it.teamId, it.seed] }), index("run_of_team").on(it.teamId), index("run_at").on(it.at)],
);

/** What somebody has recorded in the game and sent in. Only they and the admins see it. */
export const recording = pgTable(
  "recording",
  {
    id: text("id").primaryKey(),
    userId: ofUser(),
    /** SHA-256 of what is in the file, so that nothing is here twice. */
    hash: text("hash").notNull().unique(),
    /** Of the file. */
    name: text("name").notNull(),
    /** Bytes, packed. */
    size: integer("size").notNull(),
    visits: jsonb("visits").$type<Visit[]>().notNull(),
    playedAt: time("played_at").notNull(),
    sentAt: time("sent_at").defaultNow().notNull(),
    /** An admin has added it to the database of the game. */
    isUsed: boolean("is_used").default(false).notNull(),
  },
  (it) => [index("recording_of_user").on(it.userId)],
);

/** A piece of its file, packed with gzip. These two tables are not in the daily copy: backup/backup.sh */
export const recordingPart = pgTable(
  "recording_part",
  {
    recordingId: text("recording_id")
      .notNull()
      .references(() => recording.id, { onDelete: "cascade" }),
    number: integer("number").notNull(),
    bytes: bytes("bytes").notNull(),
  },
  (it) => [primaryKey({ columns: [it.recordingId, it.number] })],
);

/** A simulated run to watch in 3D. src/cinema/film.ts says who may see it. */
export const film = pgTable(
  "film",
  {
    /** The part of its address. */
    id: text("id").primaryKey(),
    /** Who has made it. */
    userId: ofUser(),
    /** SHA-256 of what is in the file, so that nothing is here twice. */
    hash: text("hash").notNull().unique(),
    /** Of the map, the mission or the farm. */
    name: text("name").notNull(),
    map: integer("map").notNull(),
    mode: text("mode").notNull(),
    /** The name of the team. */
    team: text("team").notNull(),
    isSuccess: boolean("is_success").notNull(),
    ending: text("ending").notNull(),
    seconds: integer("seconds").notNull(),
    /** Bytes, packed. */
    size: integer("size").notNull(),
    madeAt: time("made_at").defaultNow().notNull(),
  },
  (it) => [index("film_of_user").on(it.userId)],
);

/** A piece of its file, packed with gzip. These two tables are not in the daily copy either: backup/backup.sh */
export const filmPart = pgTable(
  "film_part",
  {
    filmId: text("film_id")
      .notNull()
      .references(() => film.id, { onDelete: "cascade" }),
    number: integer("number").notNull(),
    bytes: bytes("bytes").notNull(),
  },
  (it) => [primaryKey({ columns: [it.filmId, it.number] })],
);

/** The simulation as it was when a contest began, so that everybody in it plays the same: server/frozen.ts */
export const frozen = pgTable("frozen", {
  /** Such as `2027-01`. Several contests can have the same one. */
  name: text("name").primaryKey(),
  /** server/version.ts */
  version: text("version").notNull(),
  madeAt: time("made_at").defaultNow().notNull(),
});

/** What a browser loads of it. They belong to the version, so that two names for the same one do not need the files twice. */
export const frozenFile = pgTable(
  "frozen_file",
  {
    version: text("version").notNull(),
    /** Such as `world.db` or `239/ground.db`: server/browser.ts */
    name: text("name").notNull(),
    kind: text("kind").notNull(),
    tag: text("tag").notNull(),
  },
  (it) => [primaryKey({ columns: [it.version, it.name] })],
);

/** A piece of such a file, packed with gzip. These two tables are not in the daily copy either: backup/backup.sh */
export const frozenPart = pgTable(
  "frozen_part",
  {
    version: text("version").notNull(),
    name: text("name").notNull(),
    number: integer("number").notNull(),
    bytes: bytes("bytes").notNull(),
  },
  (it) => [
    primaryKey({ columns: [it.version, it.name, it.number] }),
    foreignKey({ columns: [it.version, it.name], foreignColumns: [frozenFile.version, frozenFile.name] }).onDelete("cascade"),
  ],
);

/** The team with which somebody takes part in a contest, and what it did there: server/contests.ts */
export const entry = pgTable(
  "contest_entry",
  {
    id: text("id").primaryKey(),
    /** Such as `tournament/2027-01-04`. */
    contest: text("contest").notNull(),
    userId: ofUser(),
    /** Of the team. Empty if an admin did not like it. */
    name: text("name").notNull(),
    /** As the build editor reads it. */
    team: jsonb("team").notNull(),
    /** What the simulation is told about it. It stays as it is, whatever changes on the website. */
    party: jsonb("party").notNull(),
    /** The same for two teams with the same skills: `skillsOfTeam` of server/contests.ts */
    skills: text("skills").notNull(),
    runs: jsonb("runs").$type<Checkable[]>().notNull(),
    /** Of the simulation that has played them. */
    version: text("version").notNull(),
    /** One of its runs ended differently on the server. */
    isRefused: boolean("is_refused").default(false).notNull(),
    enteredAt: time("entered_at").defaultNow().notNull(),
  },
  (it) => [uniqueIndex("contest_entry_once").on(it.contest, it.userId), index("contest_entry_of_user").on(it.userId)],
);

/** One week of the tournament: server/tournament.ts */
export const tournament = pgTable("tournament", {
  /** The Monday on which it begins. */
  week: text("week").primaryKey(),
  map: integer("map").notNull(),
  mode: text("mode").notNull(),
  seeds: jsonb("seeds").$type<number[]>().notNull(),
  /** Nobody has entered, or all of its duels are over. */
  isOver: boolean("is_over").default(false).notNull(),
});

/** Two teams of the finals that play against each other. */
export const duel = pgTable(
  "duel",
  {
    week: text("week")
      .notNull()
      .references(() => tournament.week, { onDelete: "cascade" }),
    /** So many teams are still in it: 8, 4 or 2. */
    round: smallint("round").notNull(),
    number: smallint("number").notNull(),
    /** `null` if nobody is there, or if they have deleted their account. */
    one: text("one").references(() => entry.id, { onDelete: "set null" }),
    other: text("other").references(() => entry.id, { onDelete: "set null" }),
    games: jsonb("games").$type<Game[]>().notNull(),
    /** 1 or 2, once it is over. */
    winner: smallint("winner"),
  },
  (it) => [primaryKey({ columns: [it.week, it.round, it.number] }), index("duel_one").on(it.one), index("duel_other").on(it.other)],
);

/** How often something has happened on a day. */
export const counted = pgTable(
  "counted",
  {
    /** Such as `2026-12-28`, in UTC. */
    day: text("day").notNull(),
    /** Such as `page /team-finder`. */
    what: text("what").notNull(),
    count: integer("count").notNull(),
  },
  (it) => [primaryKey({ columns: [it.day, it.what] })],
);
