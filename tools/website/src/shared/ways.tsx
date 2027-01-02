import { linkTo } from "../site/now";

const LISTS = [
  ["teams", "Teams"],
  ["hero-teams", "Hero teams"],
  ["builds", "Builds"],
  ["hero-builds", "Hero builds"],
  ["routes", "Routes"],
  ["collections", "Collections"],
] as const;

/** What people share is in these lists. */
export const Ways = ({ at }: { at: (typeof LISTS)[number][0] }) => (
  <nav className="ways" aria-label="What people share">
    {LISTS.map(([key, name]) => (
      <a key={key} href={linkTo(key, null)} aria-current={at === key ? "page" : undefined}>
        {name}
      </a>
    ))}
  </nav>
);
