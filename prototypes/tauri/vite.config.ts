import { resolve } from "node:path";
import { defineConfig } from "vite";

export default defineConfig({
  clearScreen: false,
  build: {
    rollupOptions: {
      input: {
        main: resolve(__dirname, "index.html"),
        benchmark: resolve(__dirname, "benchmark.html"),
      },
    },
  },
  server: {
    strictPort: true,
  },
});
