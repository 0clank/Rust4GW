import { defineConfig } from "vite";

export default defineConfig({
  // The database of the repository is served as world.db
  publicDir: "../../world",
  // One page: a missing world.db is then answered with 404 and not with the page itself
  appType: "mpa",
  // The built page works from any folder
  base: "./",
  // The lists of outposts and exits belong to the bots
  server: { fs: { allow: [".", "../../crates/gw-data/src"] } },
});
