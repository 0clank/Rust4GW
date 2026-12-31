import { linkTo } from "../site/now";

/** What people share is in three lists. */
export const Ways = ({ at }: { at: "routes" | "teams" | "collections" }) => (
  <nav className="ways" aria-label="What people share">
    <a href={linkTo("routes", null)} aria-current={at === "routes" ? "page" : undefined}>
      Routes
    </a>
    <a href={linkTo("teams", null)} aria-current={at === "teams" ? "page" : undefined}>
      Teams
    </a>
    <a href={linkTo("collections", null)} aria-current={at === "collections" ? "page" : undefined}>
      Collections
    </a>
  </nav>
);
