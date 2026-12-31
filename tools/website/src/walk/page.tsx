// The page of a map on foot: /walk?map=ferndale, with the place to begin at in `at` and the direction in `turn`.

import "../site/look.css";
import { useMemo, useState } from "react";
import { useFiles } from "../database/frame";
import { Bar } from "../site/bar";
import { LoadingScreen } from "../site/loading";
import { openedTool } from "../site/needs";
import { setAddress, setNow, useNow } from "../site/now";
import { Walk, type Start } from "./walk";

/** Somebody who has not chosen a map yet begins here. */
const FIRST = "shing-jea-monastery";

function placeIn(address: string): Omit<Start, "map"> {
  const all = new URLSearchParams(address);
  const [x, y] = (all.get("at") ?? "").split(",").map(Number);
  const turn = Number(all.get("turn") ?? NaN);
  return { at: x !== undefined && y !== undefined && Number.isFinite(x) && Number.isFinite(y) ? [x, y] : undefined, turn: Number.isFinite(turn) ? (turn * Math.PI) / 180 : undefined };
}

export function WalkPage() {
  const { files, failed } = useFiles("maps", "foes", "npcs");
  const now = useNow();
  const [first] = useState(() => ({ map: now.map, ...placeIn(location.search) }));
  /** The one to which the walker went through an exit. */
  const [walked, setWalked] = useState<string | null>(null);
  const maps = files?.maps.maps;
  const slug = now.map ?? FIRST;
  const map = maps?.find((it) => it.slug === slug && it.hasGround) ?? maps?.find((it) => it.slug === FIRST);
  // It begins anew when somebody chooses another map, but not when the walker went there
  const [begun, begin] = useState<string | null>(null);
  if (map && begun !== map.slug && walked !== map.slug) begin(map.slug);
  const start = useMemo<Start | null>(() => {
    const own = maps?.find((it) => it.slug === begun);
    if (!own) return null;
    return first.map === own.slug || first.map === null ? { map: own.id, at: first.at, turn: first.turn } : { map: own.id };
  }, [maps, begun]);
  if (!start) {
    return (
      <>
        <Bar at="walk" />
        <LoadingScreen of={openedTool("walk")} failed={failed} />
      </>
    );
  }
  return (
    <div className="walk-page">
      <Bar at="walk" choose={(to) => setAddress({ map: to?.slug ?? null, at: null, turn: null })} />
      <Walk
        start={start}
        went={(to) => {
          if (to.slug === slug) return;
          setWalked(to.slug);
          setNow({ map: to.slug });
          setAddress({ map: to.slug, at: null, turn: null });
        }}
      />
    </div>
  );
}
