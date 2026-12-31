import "../site/look.css";
import "../site/lists.css";
import "../database/style.css";
import "../shared/style.css";
import "./style.css";
import { useChosen, useFiles } from "../database/frame";
import { Bar } from "../site/bar";
import { LoadingScreen } from "../site/loading";
import { openedTool } from "../site/needs";
import type { Collection } from "./collections";
import { CollectionList } from "./list";
import { CollectionPage } from "./one";

/** `one` is `undefined` for the list, and `null` if there is none with this address. */
export function Collections({ one }: { one: Collection | null | undefined }) {
  const chosen = useChosen(one === undefined ? "collections" : undefined);
  const { files, failed } = useFiles("maps");
  return (
    <>
      <Bar at="collections" choose={chosen.choose} />
      {one === null ? (
        <p className="starting">
          This is not there any more. <a href="/collections">See all collections</a>
        </p>
      ) : !files ? (
        <LoadingScreen of={openedTool("collections")} failed={failed} />
      ) : one ? (
        <CollectionPage one={one} maps={files.maps.maps} />
      ) : (
        <CollectionList maps={files.maps.maps} chosen={chosen} />
      )}
    </>
  );
}
