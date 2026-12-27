// What is chosen on a page stands behind the `?` of its address, so that it can be shared and is there again after a reload.

import { useEffect, useMemo, useState } from "preact/hooks";
import { keep, readKept } from "./kept";
import { setAddress } from "./now";

export type Values = Record<string, string | null>;

export interface Address {
  /** The value with this name, or nothing. */
  get: (name: string) => string | null;
  has: (name: string) => boolean;
  /** `null` takes a value away. */
  set: (values: Values) => void;
}

const keyOf = (name: string) => `${name}.address`;
/** These are chosen in the bar for all pages, or are only meant for now. */
const NOT_KEPT = ["map", "mode", "q", "farm"];
const keptIn = (text: string) => [...new URLSearchParams(text)].filter(([it]) => !NOT_KEPT.includes(it));

/** With a name, what is chosen also stays in this browser: a page that is opened without anything of that in its address begins with it. */
export function useAddress(name?: string): Address {
  const [text, setText] = useState(() => {
    const last = name && keptIn(location.search).length === 0 ? readKept(keyOf(name)) : null;
    if (typeof last === "string") setAddress(Object.fromEntries(keptIn(last)));
    return location.search;
  });
  useEffect(() => {
    if (name) keep(keyOf(name), new URLSearchParams(keptIn(text)).toString());
  }, [text]);
  useEffect(() => {
    const change = () => setText(location.search);
    addEventListener("popstate", change);
    return () => removeEventListener("popstate", change);
  }, []);
  return useMemo(() => {
    const values = new URLSearchParams(text);
    return {
      get: (name) => values.get(name),
      has: (name) => values.has(name),
      set: (next) => {
        setAddress(next);
        setText(location.search);
      },
    };
  }, [text]);
}
