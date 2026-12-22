import { fileURLToPath } from "node:url";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

const here = (path: string) => fileURLToPath(new URL(path, import.meta.url));

// La interfaz de Android sale a los assets del APK y usa el mismo kit que la de Windows.
export default defineConfig({
  root: here("./mobile"),
  plugins: [react(), tailwindcss()],
  resolve: { alias: { "/src": here("./src") } },
  build: {
    outDir: here("../android/app/src/main/assets/ui"),
    emptyOutDir: true,
    target: "chrome111",
    modulePreload: false,
    rollupOptions: { output: { entryFileNames: "app.js", assetFileNames: "app[extname]", codeSplitting: false } },
  },
});
