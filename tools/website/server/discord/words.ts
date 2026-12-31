// What Discord sends and wants to get, as far as our bot needs it: https://docs.discord.com/developers/interactions/receiving-and-responding

export const ASKED = { ping: 1, command: 2, autocomplete: 4 } as const;
export const ANSWER = { pong: 1, message: 4, choices: 8 } as const;
/** Only whoever has asked sees the message. */
export const ONLY_FOR_YOU = 64;
export const MOST_CHOICES = 25;
/** Beside each message. */
export const COLOR = 0x6fd6bb;
/** Letters of the value of a field, and of the text above all fields: https://docs.discord.com/developers/resources/message */
export const MOST_IN_FIELD = 1_024;
export const MOST_IN_TEXT = 4_096;

export interface Option {
  name: string;
  value?: unknown;
  /** Somebody is writing it just now. */
  focused?: boolean;
}
export interface Interaction {
  type: number;
  data?: { name?: string; options?: Option[] };
}

export interface Embed {
  title: string;
  url: string;
  description?: string;
  /** Discord loads it from there. */
  thumbnail?: { url: string };
  fields?: { name: string; value: string; inline?: boolean }[];
  footer?: { text: string };
  color?: number;
}
export interface Message {
  content?: string;
  embeds?: Embed[];
  /** Buttons with links: https://docs.discord.com/developers/components/reference */
  components?: { type: 1; components: { type: 2; style: 5; label: string; url: string }[] }[];
  flags?: number;
}

/** The names and texts of the game must not turn into bold letters or links. */
export const plain = (text: string) => text.replace(/[\\*_~`|>[\]<#@]/g, "\\$&");

/** As many as there is room for, and how many are left. */
export function listed(all: readonly string[], most = MOST_IN_FIELD, between = ", "): string {
  const room = most - " and 9,999 more".length;
  let [text, count] = ["", 0];
  for (const it of all) {
    const next = count === 0 ? it : text + between + it;
    if (next.length > room) break;
    [text, count] = [next, count + 1];
  }
  return count < all.length ? `${text} and ${all.length - count} more` : text;
}

export const links = (all: [label: string, url: string][]): Message["components"] => [{ type: 1, components: all.map(([label, url]) => ({ type: 2, style: 5, label, url })) }];
