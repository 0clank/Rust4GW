import { createFileRoute } from "@tanstack/react-router";
import { BuildEditor } from "../build-editor/main";
import { titled } from "../site/titled";

export const Route = createFileRoute("/build-editor")({ head: () => titled("Build editor"), component: BuildEditor });
