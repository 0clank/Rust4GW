import { createFileRoute } from "@tanstack/react-router";
import { CampaignPage } from "../campaign/page";
import { titled } from "../site/titled";

export const Route = createFileRoute("/campaign/{-$part}")({ head: () => titled("Campaign"), component: Page });

function Page() {
  const { part } = Route.useParams();
  return <CampaignPage key={part} slug={part ?? null} />;
}
