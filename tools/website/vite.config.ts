import { tanstackStart } from "@tanstack/react-start/plugin/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig(({ isSsrBuild, mode }) => ({
  // What is built with `--ssr` are single programs for Node: the server itself, and scripts. The tests are neither
  plugins: isSsrBuild || mode === "test" ? [] : [tanstackStart(), react()],
  // The map viewer has the lists of outposts and exits in it
  server: { port: 5180, strictPort: true, fs: { allow: [".", "../../crates/gw-data/src", "../../bots/farms"] } },
}));
