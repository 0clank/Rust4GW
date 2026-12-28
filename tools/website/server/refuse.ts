import { setResponseStatus } from "@tanstack/react-start/server";

/** Says no to a page, in words that it can show. */
export function refuse(status: number, why: string): never {
  setResponseStatus(status);
  throw new Error(why);
}
