import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { useEffect, useState } from "react";
import { useFiles } from "../database/frame";
import { Bar } from "../site/bar";
import { LoadingScreen } from "../site/loading";
import { openedTool } from "../site/needs";
import { useKnown } from "../team-finder/known";
import { Guide } from "./guide";
import { readGuides } from "./store";

export function VanquishGuidePage() {
  const [, , slug = ""] = location.pathname.split("/");
  const { files, failed } = useFiles("maps", "foes", "runs");
  const { known, wrong } = useKnown();
  const [isRead, setRead] = useState(false);
  useEffect(() => void readGuides().then(() => setRead(true)), []);
  if (files && known && isRead) return <Guide files={files} known={known} slug={decodeURIComponent(slug)} />;
  return (
    <>
      <Bar at="vanquish-guide" />
      <LoadingScreen of={openedTool("vanquish-guide")} failed={failed || wrong} />
    </>
  );
}
