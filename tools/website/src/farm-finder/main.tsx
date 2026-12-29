import "../site/look.css";
import "../site/lists.css";
import "../community/picture.css";
import "./style.css";
import { useEffect, useState } from "react";
import { askTrips } from "../community/calls";
import type { Trips } from "../community/routes";
import { useFiles } from "../database/frame";
import { Bar } from "../site/bar";
import { follow } from "../site/load";
import { LoadingScreen } from "../site/loading";
import { openedTool } from "../site/needs";
import { FarmFinder } from "./finder";

export function FarmFinderPage() {
  const { files, failed } = useFiles("maps", "foes", "items", "runs");
  const [asked, setAsked] = useState<Trips | "failed" | null>(null);
  // Without them there are still the whole maps
  useEffect(() => void follow("trips", () => askTrips()).then(setAsked, (error: unknown) => (console.error(error), setAsked("failed"))), []);
  if (files && asked) return <FarmFinder files={files} asked={asked === "failed" ? null : asked} />;
  return (
    <>
      <Bar at="farm-finder" />
      <LoadingScreen of={openedTool("farm-finder")} failed={failed} />
    </>
  );
}
