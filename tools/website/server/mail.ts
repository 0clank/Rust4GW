// Sends emails, if Coolify was told through whom. Only two are ever sent: one to confirm an address, and one to set a new password.

import { createTransport } from "nodemailer";

export interface Mail {
  to: string;
  subject: string;
  text: string;
}
export type Send = (mail: Mail) => Promise<void>;

/** `null` if nobody sends them. Then addresses are not confirmed, and an admin helps with forgotten passwords. */
export function mailFrom(env: Record<string, string | undefined>): Send | null {
  const { SMTP_HOST: host, SMTP_PORT, SMTP_USER: user, SMTP_PASSWORD: pass, MAIL_FROM: from } = env;
  if (!host || !from) return null;
  const port = Number(SMTP_PORT) || 587;
  // Port 465 is encrypted from the first byte on. All others begin without, and have to go on with it, because the password follows
  const transport = createTransport({ host, port, secure: port === 465, requireTLS: port !== 465, ...(user ? { auth: { user, pass } } : {}), connectionTimeout: 10_000 });
  return async (mail) => {
    await transport.sendMail({ from, ...mail });
  };
}
