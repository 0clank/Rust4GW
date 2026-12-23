import { defineConfig } from "vite";

export default defineConfig({
  // One page: a missing world.db is then answered with 404 and not with the page itself
  appType: "mpa",
  // The built page works from any folder
  base: "./",
});
