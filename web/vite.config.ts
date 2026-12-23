import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";
import { viteSingleFile } from "vite-plugin-singlefile";

// The build is one self-contained index.html so the binary embeds a single file.
export default defineConfig({
  plugins: [react(), viteSingleFile()],
  server: {
    proxy: { "/api": { target: "http://127.0.0.1:7878", changeOrigin: true } },
  },
  test: { environment: "node" },
});
