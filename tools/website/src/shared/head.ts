// What a chat shows of a link to something that somebody shares.

import { count } from "../site/words";
import { ANY_MAP, KINDS, type SharedOne } from "./shared";

export const aboutShared = (one: SharedOne) =>
  `A ${KINDS[one.kind].one} by ${one.by}${one.map === ANY_MAP || one.kind === "route" ? "" : `, ${one.mode} mode`}${one.stars === null ? "" : `, ${one.stars.toFixed(1)} of 5 stars from ${count(one.ratings, "person", "people")}`}. ${one.note}`.trim();

export const headOf = (name: string, about: string) => ({
  meta: [
    { title: `${name} - Rust4GW` },
    { name: "description", content: about },
    { property: "og:title", content: name },
    { property: "og:description", content: about.slice(0, 300) },
    { property: "og:site_name", content: "Rust4GW" },
    { property: "og:type", content: "website" },
  ],
});

/** `data` is what `askOne` answers, and nothing for the list, which is called `title`. */
export function headOfShared(data: string | null | undefined, title: string) {
  const one = data ? (JSON.parse(data) as SharedOne | null) : null;
  return one ? headOf(one.name, aboutShared(one)) : { meta: [{ title: `${title} - Rust4GW` }] };
}
