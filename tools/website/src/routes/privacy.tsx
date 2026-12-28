import { createFileRoute } from "@tanstack/react-router";
import { createServerFn } from "@tanstack/react-start";
import { PrivacyPage } from "../about/privacy";
import { titled } from "../site/titled";

/** How to reach whoever runs this server. Coolify knows it. */
const askContact = createServerFn({ method: "GET" }).handler(async () => process.env.CONTACT ?? "");

export const Route = createFileRoute("/privacy")({
  head: () => titled("What is stored"),
  loader: () => askContact(),
  component: () => <PrivacyPage contact={Route.useLoaderData()} />,
});
