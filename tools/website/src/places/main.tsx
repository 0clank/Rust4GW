import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { useFiles, Waiting } from "../database/frame";
import { QUESTIONS } from "../site/pages";
import { PlacesPage } from "./places";

export default function PlacesOfOne() {
  const address = new URLSearchParams(location.search);
  const asked = QUESTIONS.find((it) => address.has(it)) ?? "drops";
  const { files, failed } = useFiles("maps", "foes", "items", "npcs", "pets");
  return files ? <PlacesPage files={files} asked={asked} slug={address.get(asked) ?? ""} /> : <Waiting failed={failed} what="places" />;
}
