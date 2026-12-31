import { createFileRoute } from "@tanstack/react-router";
import { ToursPage } from "../flight/page";
import { titled } from "../site/titled";

export const Route = createFileRoute("/tours/{-$mission}")({ head: () => titled("Mission tours"), component: Page });

function Page() {
  const { mission } = Route.useParams();
  return <ToursPage key={mission} slug={mission ?? null} />;
}
