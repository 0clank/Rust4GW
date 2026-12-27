import "../site/look.css";
import "./style.css";
import { render } from "preact";
import { Bar } from "../site/bar";
import { StartPage } from "./start";

// Teams were shared with the address of the start page before there were others: build-editor/link.ts
if (location.hash.startsWith("#team=")) location.replace(`/build-editor${location.hash}`);
else {
  render(
    <>
      <Bar />
      <StartPage />
    </>,
    document.getElementById("page")!,
  );
}
