import { linkTo } from "../site/now";

/** What people share is in two lists. */
export const Ways = ({ at }: { at: "routes" | "teams" }) => (
  <nav className="ways" aria-label="What people share">
    <a href={linkTo("routes", null)} aria-current={at === "routes" ? "page" : undefined}>
      Routes
    </a>
    <a href={linkTo("teams", null)} aria-current={at === "teams" ? "page" : undefined}>
      Teams
    </a>
  </nav>
);
