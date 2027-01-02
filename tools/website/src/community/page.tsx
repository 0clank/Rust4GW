import "../site/look.css";
import "../site/lists.css";
import "../database/style.css";
import "../shared/style.css";
import "./picture.css";
import "./style.css";
import { useChosen, useFiles } from "../database/frame";
import { SharedPage } from "../shared/one";
import { Bar } from "../site/bar";
import { LoadingScreen } from "../site/loading";
import { openedTool } from "../site/needs";
import type { AnyRoute } from "./calls";
import { Routes } from "./list";
import { RouteOfBot } from "./one";

/** `one` is `undefined` for the list, and `null` if there is none with this address. */
export function Community({ one }: { one: AnyRoute | null | undefined }) {
  const chosen = useChosen(one === undefined ? "routes" : undefined);
  const { files, failed } = useFiles("maps");
  return (
    <>
      <Bar at="routes" choose={chosen.choose} />
      {one === null ? (
        <p className="starting">
          This is not there any more. <a href="/routes">See all routes</a>
        </p>
      ) : !files ? (
        <LoadingScreen of={openedTool("routes")} failed={failed} />
      ) : !one ? (
        <Routes maps={files.maps.maps} chosen={chosen} />
      ) : one.ours ? (
        <RouteOfBot one={one.ours} shared={one.shared} maps={files.maps.maps} />
      ) : (
        one.shared && <SharedPage one={one.shared} maps={files.maps.maps} />
      )}
    </>
  );
}
