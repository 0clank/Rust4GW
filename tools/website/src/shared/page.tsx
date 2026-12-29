import "../site/look.css";
import "../site/lists.css";
import "../database/style.css";
import "../community/picture.css";
import "../community/style.css";
import "./style.css";
import { useChosen, useFiles } from "../database/frame";
import { Bar } from "../site/bar";
import { LoadingScreen } from "../site/loading";
import { openedTool } from "../site/needs";
import { SharedList } from "./list";
import { SharedPage } from "./one";
import type { SharedOne } from "./shared";

/** `one` is `undefined` for the list, and `null` if there is none with this address. */
export function Shared({ one }: { one: SharedOne | null | undefined }) {
  const chosen = useChosen(one === undefined ? "teams" : undefined);
  const { files, failed } = useFiles("maps");
  return (
    <>
      <Bar at={one?.kind === "way" ? "routes" : "teams"} choose={chosen.choose} />
      {one === null ? (
        <p className="starting">
          This is not there any more. <a href="/teams">See the teams of other players</a>
        </p>
      ) : !files ? (
        <LoadingScreen of={openedTool("teams")} failed={failed} />
      ) : one ? (
        <SharedPage one={one} maps={files.maps.maps} />
      ) : (
        <SharedList maps={files.maps.maps} chosen={chosen} />
      )}
    </>
  );
}
