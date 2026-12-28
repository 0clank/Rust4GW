// Begins in the browser. Without React's strict mode, which does everything twice while one works on the pages: they start simulations.

import { StartClient } from "@tanstack/react-start/client";
import { startTransition } from "react";
import { hydrateRoot } from "react-dom/client";

startTransition(() => void hydrateRoot(document, <StartClient />));
