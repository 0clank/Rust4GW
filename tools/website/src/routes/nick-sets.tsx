import { createFileRoute } from "@tanstack/react-router";
import { NickPage } from "../nick/page";
import { titled } from "../site/titled";

export const Route = createFileRoute("/nick-sets")({ head: () => titled("Nick sets"), component: NickPage });
