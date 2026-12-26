// Pictures and descriptions of skills. They are not part of this repository: the page gets them through its own server from the
// Guild Wars Wiki, which keeps them in the folder `data`, in the same files as the window of Rust4GW. See server/wiki.ts.

/** A piece of a description: words, or a number that grows with the attribute. */
export type Piece = string | { low: number; high: number };

/** `5...17` are the values at the ranks 0 and 15, as in the game. */
export function piecesOf(description: string): Piece[] {
  const pieces: Piece[] = [];
  let next = 0;
  for (const found of description.matchAll(/(\d+(?:\.\d+)?)\.\.\.(\d+(?:\.\d+)?)/g)) {
    pieces.push(description.slice(next, found.index), { low: Number(found[1]), high: Number(found[2]) });
    next = found.index + found[0].length;
  }
  pieces.push(description.slice(next));
  return pieces.filter((it) => it !== "");
}

/** https://wiki.guildwars.com/wiki/Template:Gr: it grows evenly, and on above 15 */
export const atRank = ({ low, high }: { low: number; high: number }, rank: number) =>
  Math.round(low + ((high - low) * rank) / 15);

const described = new Map<number, Promise<string>>();
let waiting: { id: number; done: (text: string) => void }[] = [];

/** The description of a skill, without the line of its costs. Empty if the wiki has none or cannot be reached. */
export function description(id: number): Promise<string> {
  const known = described.get(id);
  if (known) return known;
  const asked = new Promise<string>((done) => {
    waiting.push({ id, done });
    if (waiting.length === 1) setTimeout(askForAll, 30);
  });
  described.set(id, asked);
  return asked;
}

async function askForAll() {
  const all = waiting;
  waiting = [];
  let texts: Record<string, string> = {};
  try {
    const answer = await fetch(`/wiki/descriptions?ids=${all.map((it) => it.id).join(",")}`);
    if (answer.ok) texts = (await answer.json()) as typeof texts;
  } catch {
    // The page then shows what the database knows
  }
  for (const { id, done } of all) {
    const text = texts[id];
    // What could not be had can be asked for again
    if (text === undefined) described.delete(id);
    done(text?.split("\n").slice(1).join("\n") ?? "");
  }
}

export const pictureOf = (id: number) => `/wiki/picture/${id}.jpg`;
