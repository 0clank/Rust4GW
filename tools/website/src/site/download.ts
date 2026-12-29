// Reads what the server sends and tells how far that is.

export interface Progress {
  done: number;
  /** Null if the server does not say it */
  total: number | null;
}

/** The header with the size of a packed file before it was packed. A browser only sees the unpacked bytes, so it cannot use the length. */
export const UNPACKED = "x-unpacked-size";

export async function read(answer: Response, told: (progress: Progress) => void): Promise<Uint8Array<ArrayBuffer>> {
  // A packed file is longer than its length says
  const isPacked = answer.headers.has("content-encoding");
  const length = Number(answer.headers.get(UNPACKED) ?? (isPacked ? 0 : answer.headers.get("content-length")));
  const total = length > 0 ? length : null;
  told({ done: 0, total });
  if (!answer.body) return new Uint8Array(await answer.arrayBuffer());
  const parts: Uint8Array[] = [];
  let done = 0;
  for (const reader = answer.body.getReader(); ; ) {
    const part = await reader.read();
    if (part.done) break;
    parts.push(part.value);
    done += part.value.length;
    told({ done, total });
  }
  const all = new Uint8Array(done);
  let at = 0;
  for (const part of parts) {
    all.set(part, at);
    at += part.length;
  }
  return all;
}

/** Null if there is no such file. */
export async function download(url: string, told: (progress: Progress) => void, signal?: AbortSignal): Promise<Uint8Array | null> {
  const answer = await fetch(url, signal ? { signal } : {});
  return answer.ok ? read(answer, told) : null;
}

/** Such as `14.0 of 22.5 MB`, or `78 KB` for a small one. */
export function sizeOf({ done, total }: Progress): string {
  const isSmall = (total ?? done) < 1e6;
  const said = (bytes: number) => (isSmall ? String(Math.round(bytes / 1e3)) : (bytes / 1e6).toFixed(1));
  return `${said(done)}${total === null ? "" : ` of ${said(total)}`} ${isSmall ? "KB" : "MB"}`;
}

/** Seconds that the rest takes at the speed so far. Null as long as nobody can tell. */
export function secondsLeft(all: readonly Progress[], seconds: number): number | null {
  if (all.some(({ total }) => total === null)) return null;
  const done = all.reduce((sum, one) => sum + one.done, 0);
  const total = all.reduce((sum, one) => sum + (one.total ?? 0), 0);
  // The first moments say little
  return seconds < 0.5 || done === 0 ? null : Math.ceil((seconds * (total - done)) / done);
}

/** Such as "About 5 seconds left. ", and nothing if nobody can tell or if it is there already. */
export function wordsLeft(seconds: number | null): string {
  if (seconds === null || seconds <= 0) return "";
  const [value, unit] = seconds < 90 ? [seconds, "second"] : [Math.round(seconds / 60), "minute"];
  return `About ${value} ${unit}${value === 1 ? "" : "s"} left. `;
}
