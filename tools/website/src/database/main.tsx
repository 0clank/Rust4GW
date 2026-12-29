import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { useState, type ReactNode } from "react";
import { Bar } from "../site/bar";
import type { Files } from "../site/data";
import { LoadingScreen } from "../site/loading";
import { NEEDS, openedTool } from "../site/needs";
import { chooseTeam, openTeam } from "../site/now";
import type { ToolKey } from "../site/pages";
import { FoePage } from "./foe";
import { TEAM } from "./elites";
import { FoesPage } from "./foes";
import { useChosen, useFiles, type Chosen } from "./frame";
import { ItemPage } from "./item";
import { ItemsPage } from "./items";
import { NpcPage } from "./npc";
import { NpcsPage } from "./npcs";
import { PetPage } from "./pet";
import { PetsPage } from "./pets";
import { QuestPage } from "./quest";
import { QuestsPage } from "./quests";

type Shown = "foes" | "items" | "pets" | "npcs" | "quests";

const PAGES: Record<Shown, (props: { files: Files; chosen: Chosen; slug: string }) => ReactNode> = {
  foes: (it) => (it.slug ? <FoePage {...it} /> : <FoesPage {...it} />),
  items: (it) => (it.slug ? <ItemPage {...it} /> : <ItemsPage {...it} />),
  pets: (it) => (it.slug ? <PetPage {...it} /> : <PetsPage {...it} />),
  npcs: (it) => (it.slug ? <NpcPage {...it} /> : <NpcsPage {...it} />),
  quests: (it) => (it.slug ? <QuestPage {...it} /> : <QuestsPage {...it} />),
};

function Database({ at, slug }: { at: Shown; slug: string }) {
  const Page = PAGES[at];
  const chosen = useChosen(slug === "" ? at : undefined);
  const { files, failed } = useFiles(...NEEDS[at]);
  const [team, setTeam] = useState(() => openTeam() ?? "Choose a team");
  const pick = (saved: string | null) => {
    if (saved === null) return;
    chooseTeam(saved);
    setTeam(saved);
    dispatchEvent(new Event(TEAM));
  };
  return (
    <>
      <Bar at={at satisfies ToolKey} choose={chosen.choose} team={at === "foes" && chosen.address.has("elite") ? { name: team, pick } : undefined} />
      {files ? <Page files={files as Files} chosen={chosen} slug={slug} /> : <LoadingScreen of={openedTool(at)} failed={failed} />}
    </>
  );
}

export function DatabasePage() {
  const [, at = "", slug = ""] = location.pathname.split("/");
  return <Database at={at in PAGES ? (at as Shown) : "foes"} slug={slug} />;
}
