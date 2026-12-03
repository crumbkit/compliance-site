import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import { complianceSite } from "./src/compliance-site/inline.ts";

export default defineConfig({
  // `vite build --mode compliance` builds compliance.html, the Compliance
  // site, as one file with its script and styles inside it.
  plugins: [react(), complianceSite()],
  // Vite resolves the "@/" paths that tsconfig.json declares.
  resolve: { tsconfigPaths: true },
  build: {
    outDir: "dist",
    // A source map would double the committed bundle (EMB-3).
    sourcemap: false,
    // The size step enforces the project's budget (APP-3). This limit only
    // keeps Vite's own fixed warning out of the output.
    chunkSizeWarningLimit: 4096,
  },
});
