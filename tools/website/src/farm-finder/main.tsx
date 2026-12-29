import "../site/look.css";
import "../site/lists.css";
import "../community/picture.css";
import "./style.css";
import { useFiles, Waiting } from "../database/frame";
import { FarmFinder } from "./finder";

export function FarmFinderPage() {
  const { files, failed } = useFiles("maps", "foes", "items", "runs");
  return files ? <FarmFinder files={files} /> : <Waiting failed={failed} what="farms" />;
}
