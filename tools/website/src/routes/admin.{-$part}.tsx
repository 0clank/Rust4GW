import { createFileRoute } from "@tanstack/react-router";
import { AdminPage } from "../admin/page";
import { titled } from "../site/titled";

// Everybody may load the page, but only admins get something to see: server/asked.ts
export const Route = createFileRoute("/admin/{-$part}")({ head: () => titled("Admin dashboard"), component: Page });

function Page() {
  return <AdminPage part={Route.useParams().part} />;
}
