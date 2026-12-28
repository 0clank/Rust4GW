// Asks Better Auth for what a page does: sign in, sign out, and change a password. Its answers are in English, but some are not for people.

const WORDS: Record<string, string> = {
  INVALID_EMAIL_OR_PASSWORD: "The email or the password is wrong.",
  INVALID_PASSWORD: "The password is wrong.",
  INVALID_TOKEN: "This link does not work any more. Ask for a new one.",
  EMAIL_NOT_VERIFIED: "Confirm your email first. A link has just been sent to it.",
  USER_ALREADY_EXISTS_USE_ANOTHER_EMAIL: "There is already an account with this email. Sign in with it.",
  PASSWORD_TOO_SHORT: "The password needs at least 8 characters.",
  PASSWORD_TOO_LONG: "The password can have 128 characters at most.",
  INVALID_EMAIL: "This is not an email.",
};

/** Throws what a person can read. */
async function ask(path: string, body: object = {}): Promise<Record<string, unknown>> {
  const answer = await fetch(`/api/auth${path}`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const said = (await answer.json().catch(() => null)) as { code?: string; message?: string } | null;
  if (answer.status === 429) throw new Error("That was too often. Wait a minute.");
  if (!answer.ok) throw new Error(WORDS[said?.code ?? ""] ?? said?.message ?? "The server does not answer. Try again in a minute.");
  return (said as Record<string, unknown> | null) ?? {};
}

const HERE = "/account";

/** Leads to Discord, and from there back to the account page. */
export async function goToDiscord(isAdded: boolean) {
  const { url } = await ask(isAdded ? "/link-social" : "/sign-in/social", { provider: "discord", callbackURL: HERE, errorCallbackURL: HERE });
  location.assign(String(url));
}
export const signIn = (email: string, password: string) => ask("/sign-in/email", { email, password });
/** `false` if the email has to be confirmed first. */
export const signUp = async (name: string, email: string, password: string) => (await ask("/sign-up/email", { name, email, password, callbackURL: HERE })).token != null;
export const signOut = () => ask("/sign-out");
export const askForPassword = (email: string) => ask("/request-password-reset", { email });
export const setPassword = (token: string, newPassword: string) => ask("/reset-password", { token, newPassword });
export const changePassword = (currentPassword: string, newPassword: string) => ask("/change-password", { currentPassword, newPassword, revokeOtherSessions: true });
export const changeName = (name: string) => ask("/update-user", { name });
