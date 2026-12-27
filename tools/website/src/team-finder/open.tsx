import { useState } from "preact/hooks";
import { linkTo as linkToEditor } from "../build-editor/link";
import type { Game } from "../build-editor/numbers";
import type { Team } from "../build-editor/team";
import { Sign } from "../site/ui";

/** The build editor gets the whole team in the link, and maybe a simulation to play. */
export function OpenButton({ game, team, runs = null, text, isMain = runs === null }: { game: Game; team: Team; runs?: number | null; text: string; isMain?: boolean }) {
  const [failed, setFailed] = useState(false);
  const open = () =>
    linkToEditor(game, { team, simulation: runs === null ? null : { runs, seed: 1 } }).then(
      (hash) => location.assign(`/build-editor${hash}`),
      () => setFailed(true),
    );
  return (
    <button type="button" class={isMain ? "button is-main" : "button"} onClick={() => void open()}>
      {runs !== null && <Sign of="play" size={13} />}
      {failed ? "This team does not fit into a link" : text}
    </button>
  );
}
