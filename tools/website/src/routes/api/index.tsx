import { createFileRoute } from "@tanstack/react-router";
import { createServerFn } from "@tanstack/react-start";
import { addBot } from "../../../server/discord/here";
import { ApiPage } from "../../api/page";
import { titled } from "../../site/titled";

/** Where one adds our bot to Discord. */
const askBot = createServerFn({ method: "GET" }).handler(async () => addBot());

export const Route = createFileRoute("/api/")({
  head: () => titled("Public API"),
  loader: () => askBot(),
  component: () => <ApiPage bot={Route.useLoaderData()} />,
});
