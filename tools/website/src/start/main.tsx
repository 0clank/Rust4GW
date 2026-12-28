import "../site/look.css";
import "./style.css";
import { Bar } from "../site/bar";
import { StartPage as Start } from "./start";

export function StartPage() {
  // Teams were shared with the address of the start page before there were others: build-editor/link.ts
  if (location.hash.startsWith("#team=")) {
    location.replace(`/build-editor${location.hash}`);
    return null;
  }
  return (
    <>
      <Bar />
      <Start />
    </>
  );
}
