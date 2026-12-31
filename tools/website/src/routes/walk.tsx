import { createFileRoute } from "@tanstack/react-router";
import { titled } from "../site/titled";
import { WalkPage } from "../walk/page";

export const Route = createFileRoute("/walk")({ head: () => titled("On foot"), component: WalkPage });
