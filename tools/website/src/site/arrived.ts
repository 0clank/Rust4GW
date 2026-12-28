import { useEffect, useRef } from "react";
import { hearArrived } from "./kept";

/** Does something each time when another device of the same account has changed what is kept with this key. */
export function useArrived(key: string, show: () => void) {
  const newest = useRef(show);
  newest.current = show;
  useEffect(() => hearArrived((it) => void (it === key && newest.current())), [key]);
}
