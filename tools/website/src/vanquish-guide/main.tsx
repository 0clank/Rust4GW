import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { useEffect, useState } from "react";
import { useFiles, Waiting } from "../database/frame";
import { useKnown } from "../team-finder/known";
import { Guide } from "./guide";
import { readGuides } from "./store";

export function VanquishGuidePage() {
  const [, , slug = ""] = location.pathname.split("/");
  const { files, failed } = useFiles("maps", "foes", "runs");
  const { known, wrong } = useKnown();
  const [isRead, setRead] = useState(false);
  useEffect(() => void readGuides().then(() => setRead(true)), []);
  return files && known && isRead ? <Guide files={files} known={known} slug={decodeURIComponent(slug)} /> : <Waiting failed={failed || wrong} what="guide" />;
}
