import { defineConfig } from "vite";

// Tauri expects a fixed port and must see Rust-side errors in the terminal.
export default defineConfig({
  clearScreen: false,
  server: { port: 5173, strictPort: true, host: process.env.TAURI_DEV_HOST || false },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: { target: "es2021", outDir: "dist", emptyOutDir: true },
});
