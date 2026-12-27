// What is chosen on a page stands behind the `?` of its address, so that it can be shared and is there again after a reload.

import { useEffect, useMemo, useState } from "preact/hooks";
import { setAddress } from "./now";

export type Values = Record<string, string | null>;

export interface Address {
  /** The value with this name, or nothing. */
  get: (name: string) => string | null;
  has: (name: string) => boolean;
  /** `null` takes a value away. */
  set: (values: Values) => void;
}

export function useAddress(): Address {
  const [text, setText] = useState(() => location.search);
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
