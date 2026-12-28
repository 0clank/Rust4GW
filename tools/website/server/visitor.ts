import { getRequestIP } from "@tanstack/react-start/server";

/** What tells visitors apart for `Limit`. It is never stored. */
export const visitor = (): string => getRequestIP({ xForwardedFor: true }) ?? "unknown";
