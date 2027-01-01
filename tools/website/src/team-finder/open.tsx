import { useState } from "react";
import { linkTo as linkToEditor } from "../build-editor/link";
import type { Game } from "../build-editor/numbers";
import type { Team } from "../build-editor/team";
import { Sign } from "../site/ui";

/** The build editor gets the whole team in the link, and maybe a simulation to play. The shopping list reads the same link. */
export function OpenButton(props: { game: Game; team: Team; runs?: number | null; text: string; isMain?: boolean; to?: "build-editor" | "shopping-list"; before?: () => void }) {
  const { game, team, runs = null, text, isMain = runs === null, to = "build-editor", before } = props;
  const [failed, setFailed] = useState(false);
  const open = () => {
    before?.();
    return linkToEditor(game, { team, simulation: runs === null ? null : { runs, seed: 1 } }).then(
      (hash) => location.assign(`/${to}${hash}`),
      () => setFailed(true),
    );
  };
  return (
    <button type="button" className={isMain ? "button is-main" : "button"} onClick={() => void open()}>
      {runs !== null && <Sign of="play" size={13} />}
      {failed ? "This team does not fit into a link" : text}
    </button>
  );
}
