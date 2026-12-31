import { useEffect, useState } from "react";
import type { Game } from "../build-editor/numbers";
import type { Run } from "../build-editor/runs";
import type { Team } from "../build-editor/team";
import { Sign } from "../site/ui";
import { linkToFilm } from "./link";

/** Goes to the film of one run of this team. Without `run` it is any run, and the computer of the viewer plays it first. */
export function WatchButton({ game, team, run, text, kind = "button" }: { game: Game; team: Team; run?: Run; text: string; kind?: string }) {
  const [link, setLink] = useState<string>();
  useEffect(() => {
    let isGone = false;
    linkToFilm(game, team, run?.seed ?? 1, run).then((it) => void (isGone || setLink(it)), console.error);
    return () => void (isGone = true);
  }, [team, run]);
  return (
    <a className={kind} href={link} title="In the fight cinema. Your computer draws it">
      <Sign of="play" size={13} />
      {text}
    </a>
  );
}
