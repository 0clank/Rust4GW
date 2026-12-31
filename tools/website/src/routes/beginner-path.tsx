import { createFileRoute } from "@tanstack/react-router";
import { BeginnerPage } from "../beginner/page";
import { titled } from "../site/titled";

export const Route = createFileRoute("/beginner-path")({ head: () => titled("Beginner path"), component: BeginnerPage });
