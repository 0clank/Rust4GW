// Who somebody is. Better Auth does the work: people sign in with Discord, or with an email and a password. What it does not need is not
// stored: no IP address, no key to anybody's Discord, and of those who come from there no email either.

import { randomBytes } from "node:crypto";
import { betterAuth } from "better-auth";
import { drizzleAdapter } from "better-auth/adapters/drizzle";
import { admin } from "better-auth/plugins";
import { tanstackStartCookies } from "better-auth/tanstack-start";
import { eq } from "drizzle-orm";
import { MOST_NAME } from "../src/account/me.ts";
import { mailFrom, type Send } from "./mail.ts";
import { theStore, type Store } from "./store/open.ts";
import * as tables from "./store/tables.ts";

export interface Keys {
  /** What the cookies are signed with. */
  secret: string;
  /** Of the application at https://discord.com/developers/applications */
  discord: { id: string; secret: string } | null;
  send: Send | null;
}

/** On the own computer nobody else can reach the server, so there it needs no secret. */
const OWN_SECRET = "only for the own computer, where nobody else is";

/** What Coolify was told, or `null` if nobody can sign in. */
export function keysFrom(env: Record<string, string | undefined>, isOwn = false): Keys | null {
  const { DISCORD_CLIENT_ID: id, DISCORD_CLIENT_SECRET: clientSecret, AUTH_SECRET } = env;
  const secret = AUTH_SECRET || (isOwn ? OWN_SECRET : "");
  return secret ? { secret, discord: id && clientSecret ? { id, secret: clientSecret } : null, send: mailFrom(env) } : null;
}

const MADE_UP = "@discord.invalid";
/** Better Auth needs a different one for each user, and nobody can own this one: https://www.rfc-editor.org/rfc/rfc2606 */
export const madeUpEmail = (discord: string) => `${discord}${MADE_UP}`;
export const isMadeUp = (email: string) => email.endsWith(MADE_UP);

const DAY = 24 * 60 * 60;
const HOUR = 60 * 60;

/** Others see it on what somebody shares, so it is one short line. */
const nameOf = (name: string) => name.replace(/[\p{C}\s]+/gu, " ").trim().slice(0, MOST_NAME) || "Somebody";
const withName = async <T extends { name?: string }>(it: T) => ({ data: it.name === undefined ? it : { ...it, name: nameOf(it.name) } });

/** Where one sets a new password: src/account/page.tsx */
const resetLink = (origin: string, token: string) => `${origin}/account?reset=${token}`;

export function authFor(store: Store, { discord, secret, send }: Keys) {
  return betterAuth({
    appName: "Rust4GW",
    secret,
    database: drizzleAdapter(store, { provider: "pg", schema: tables }),
    // The address of the website is that of the request. The proxy of Coolify only lets the right one through: server/host.ts
    emailAndPassword: {
      enabled: true,
      // Without emails nobody could confirm theirs
      requireEmailVerification: send !== null,
      revokeSessionsOnPasswordReset: true,
      ...(send && {
        sendResetPassword: async ({ user, url, token }) =>
          send({
            to: user.email,
            subject: "Your new password for Rust4GW",
            text: `Somebody has asked for a new password for this address. Set it here within an hour:\n\n${resetLink(new URL(url).origin, token)}\n\nIf it was not you, there is nothing to do: your password stays as it is.\n`,
          }),
      }),
    },
    ...(send && {
      emailVerification: {
        sendOnSignIn: true,
        autoSignInAfterVerification: true,
        sendVerificationEmail: async ({ user, url }) =>
          send({
            to: user.email,
            subject: "Confirm your email for Rust4GW",
            text: `Open this link within an hour to finish your account:\n\n${url}\n\nIf you have not made one, there is nothing to do.\n`,
          }),
      },
    }),
    socialProviders: discord
      ? {
          discord: {
            clientId: discord.id,
            clientSecret: discord.secret,
            disableDefaultScope: true,
            scope: ["identify"],
            mapProfileToUser: ({ id }) => ({ email: madeUpEmail(id), emailVerified: false, image: undefined }),
          },
        }
      : {},
    // Whoever is signed in with an email can add Discord, although that one has a made-up address
    account: { accountLinking: { enabled: true, allowDifferentEmails: true, trustedProviders: ["discord"], disableImplicitLinking: true } },
    // Otherwise somebody could take the made-up address of somebody else, before that one comes from Discord
    user: { validateUserInfo: ({ user, source }) => (source.method !== "oauth" && isMadeUp(user.email ?? "") ? { error: "invalid_email", errorDescription: "This is no address of an email." } : undefined) },
    session: { expiresIn: 60 * DAY, updateAge: DAY },
    databaseHooks: {
      user: { create: { before: withName }, update: { before: withName } },
      session: { create: { before: async (it) => ({ data: { ...it, ipAddress: null, userAgent: null } }) } },
      account: {
        create: { before: async (it) => ({ data: { ...it, ...NO_KEYS } }) },
        update: { before: async (it) => ({ data: { ...it, ...NO_KEYS } }) },
      },
    },
    // Nobody has to become somebody else
    disabledPaths: ["/admin/impersonate-user", "/admin/stop-impersonating"],
    telemetry: { enabled: false },
    // It would warn that it has to go by the address of the request
    logger: { level: "error" },
    // The cookies have to be the last one
    plugins: [admin({ bannedUserMessage: "This account is blocked." }), tanstackStartCookies()],
  });
}
const NO_KEYS = { accessToken: null, refreshToken: null, idToken: null, accessTokenExpiresAt: null, refreshTokenExpiresAt: null };

export type Auth = ReturnType<typeof authFor>;

let own: Keys | null | undefined;
const keys = () => (own === undefined ? (own = keysFrom(process.env, import.meta.env.DEV)) : own);
let made: { store: Store; auth: Auth } | null = null;

/** Nothing without a database, or without a secret. */
export async function theAuth(): Promise<Auth | null> {
  const own = keys();
  const store = own && (await theStore());
  if (!store) return null;
  if (made?.store !== store) made = { store, auth: authFor(store, own) };
  return made.auth;
}

/** How somebody can sign in here. */
export const waysIn = () => ({ email: keys() !== null, discord: !!keys()?.discord, mail: !!keys()?.send });

export interface Who {
  id: string;
  name: string;
  /** `null` for those who only have Discord. */
  email: string | null;
  isAdmin: boolean;
}

/** Who asks, or `null` for a visitor. Those have no cookie, and cost nothing. */
export async function whoIs(auth: () => Promise<Auth | null>, headers: Headers): Promise<Who | null> {
  if (!headers.get("cookie")?.includes("better-auth.session_token")) return null;
  const session = await (await auth())?.api.getSession({ headers });
  if (!session) return null;
  const { id, name, email, role } = session.user;
  return { id, name, email: isMadeUp(email) ? null : email, isAdmin: role === "admin" };
}

/** How this one can sign in. */
export async function waysInOf(store: Store, user: string): Promise<{ hasDiscord: boolean; hasPassword: boolean }> {
  const all = await store.select({ by: tables.account.providerId }).from(tables.account).where(eq(tables.account.userId, user));
  return { hasDiscord: all.some((it) => it.by === "discord"), hasPassword: all.some((it) => it.by === "credential") };
}

/** A link with which somebody can set a new password for a day. An admin gives it to them if there are no emails. */
export async function linkForPassword(auth: Auth, user: string, origin: string): Promise<string> {
  const token = randomBytes(24).toString("base64url");
  // node_modules/better-auth/dist/api/routes/password.mjs looks for it under this name
  await (await auth.$context).internalAdapter.createVerificationValue({ identifier: `reset-password:${token}`, value: user, expiresAt: new Date(Date.now() + 24 * HOUR * 1000) });
  return resetLink(origin, token);
}

/** Deletes somebody and all that is theirs. */
export async function forget(store: Store, user: string): Promise<void> {
  await store.delete(tables.user).where(eq(tables.user.id, user));
}
