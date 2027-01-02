// What the dashboard of the admins shows: server/admin.ts reads it, and page.tsx draws it.

import type { SharedKind } from "../shared/shared";

/** What is counted for each day, in the order of the charts. */
export const MEASURES = {
  visitors: { title: "Visitors", one: "visitor" },
  views: { title: "Opened pages", one: "page" },
  users: { title: "New accounts", one: "account" },
  runs: { title: "Simulated runs", one: "run" },
  requests: { title: "Requests to the public API", one: "request" },
} as const;
export type Measure = keyof typeof MEASURES;

/** So many days can be shown. */
export const SPANS = [7, 30, 90] as const;
export type Span = (typeof SPANS)[number];

export interface Named {
  name: string;
  count: number;
}

export interface Overview {
  /** Such as `2026-12-28`, in UTC. The last one is today. */
  days: string[];
  perDay: Record<Measure, number[]>;
  /** What was opened in these days, the most often first. */
  pages: Named[];
  api: Named[];
  users: { all: number; discord: number; password: number; /** In the last 7 days. */ active: number; recent: number; blocked: number };
  stored: { teams: number; ways: number };
  shared: { all: number; hidden: number; reported: number };
  /** What players say about teams. */
  comments: { all: number; hidden: number; reported: number };
  /** `waiting` are those that nobody has used yet, and `size` is in bytes. */
  recordings: { all: number; waiting: number; size: number };
  simulation: {
    version: string;
    runs: number;
    /** Those of the version from now. */
    current: number;
    teams: number;
    /** So many teams the server still has to play again. */
    waiting: number;
    /** How the runs ended that the server has played again in these days. */
    checks: { same: number; different: number; failed: number };
  };
  server: {
    /** Milliseconds since it was started. */
    since: number;
    /** Bytes. `room` is `null` without a limit. */
    memory: number;
    room: number | null;
    database: number;
    /** The last copy of the database, or `null` if there is none. */
    backup: { at: number; size: number; count: number } | null;
  };
  /** What Coolify was told. */
  has: { discord: boolean; mail: boolean; contact: boolean; /** `problem` is what Discord says if it does not know the commands. */ bot: "off" | "starting" | "ready" | { problem: string }; /** Why the quests of the day are not in their channel of Discord. */ post: string | null };
}

export interface UserRow {
  id: string;
  name: string;
  /** `null` for those who only have Discord. */
  email: string | null;
  isConfirmed: boolean;
  hasDiscord: boolean;
  hasPassword: boolean;
  isAdmin: boolean;
  isBlocked: boolean;
  joined: number;
  /** The last day on which they were here, or `null` if they are signed in nowhere. */
  seen: number | null;
  stored: number;
  shared: number;
}

/** What an admin can do with somebody. */
export const CHANGES = ["block", "unblock", "make admin", "no admin", "confirm", "delete"] as const;
export type Change = (typeof CHANGES)[number];

/** Something shared that somebody has reported, or that is hidden. */
export interface ReportedRow {
  id: string;
  kind: SharedKind | "collection";
  name: string;
  by: string;
  isHidden: boolean;
  reports: { by: string; why: string; at: number }[];
}
/** What an admin can do with it. */
export const VERDICTS = ["hide", "show", "keep"] as const;
export type Verdict = (typeof VERDICTS)[number];

/** "1.4 GB" */
export function bytes(value: number): string {
  const units = ["bytes", "KB", "MB", "GB"];
  const step = Math.min(units.length - 1, value < 1 ? 0 : Math.floor(Math.log(value) / Math.log(1024)));
  const size = value / 1024 ** step;
  return `${size >= 10 || step === 0 ? Math.round(size) : size.toFixed(1)} ${units[step]}`;
}

/** "3 days", "5 hours" or "12 minutes" */
export function lasting(time: number): string {
  const minutes = Math.floor(time / 60_000);
  const [value, unit] = minutes >= 2_880 ? [Math.floor(minutes / 1_440), "day"] : minutes >= 120 ? [Math.floor(minutes / 60), "hour"] : [minutes, "minute"];
  return `${value} ${unit}${value === 1 ? "" : "s"}`;
}

/** The highest line of a chart: 1, 2 or 5 with zeros, and never below what is shown. */
export function topOf(most: number): number {
  if (most <= 4) return 4;
  const step = 10 ** Math.floor(Math.log10(most));
  return [1, 2, 5, 10].map((it) => it * step).find((it) => it >= most)!;
}
