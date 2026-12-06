import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Base Vite config used by Vitest and scripts/build-all.mjs.
export default defineConfig({
  plugins: [react()],
});
