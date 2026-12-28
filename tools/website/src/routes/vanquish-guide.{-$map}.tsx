import { createFileRoute } from "@tanstack/react-router";
import { VanquishGuidePage } from "../vanquish-guide/main";
import { titled } from "../site/titled";

export const Route = createFileRoute("/vanquish-guide/{-$map}")({ head: () => titled("Vanquish guide"), component: VanquishGuidePage });
