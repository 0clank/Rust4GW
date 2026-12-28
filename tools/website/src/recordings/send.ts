// Sends a recording to the server. It is packed here first, because that makes it about ten times smaller.

import { MOST_PACKED, SEND_TO, type OwnRecording } from "./recordings";

export type Doing = "packing" | "sending";

/** Throws an error in words for the user. */
export async function sendFile(file: File, tell: (doing: Doing) => void): Promise<OwnRecording> {
  if (!/\.jsonl$/i.test(file.name)) throw new Error('This is not a recording. Their names end with ".jsonl".');
  tell("packing");
  const packed = await new Response(file.stream().pipeThrough(new CompressionStream("gzip"))).blob();
  if (packed.size > MOST_PACKED) throw new Error(`The file is too large. Packed, it can have ${MOST_PACKED / 1024 / 1024} MB.`);
  tell("sending");
  const answer = await fetch(`${SEND_TO}?${new URLSearchParams({ name: file.name })}`, { method: "POST", body: packed, headers: { "content-type": "application/gzip" } }).catch(() => {
    throw new Error("The website could not be reached. Try it again.");
  });
  const said = (await answer.json().catch(() => null)) as OwnRecording | { error: string } | null;
  if (!said || "error" in said) throw new Error(said?.error ?? "The server could not take it. Try it again later.");
  return said;
}
