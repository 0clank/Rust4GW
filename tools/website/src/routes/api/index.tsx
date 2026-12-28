import { createFileRoute } from "@tanstack/react-router";
import { ApiPage } from "../../api/page";
import { titled } from "../../site/titled";

export const Route = createFileRoute("/api/")({ head: () => titled("Public API"), component: ApiPage });
