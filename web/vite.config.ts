import adapter from "@sveltejs/adapter-static";
import { sveltekit } from "@sveltejs/kit/vite";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [
    tailwindcss(),
    sveltekit({
      adapter: adapter({
        pages: "../pkg/webchat/static",
        assets: "../pkg/webchat/static",
        fallback: "index.html",
        precompress: false,
      }),
      serviceWorker: { register: false },
    }),
  ],
  // `bun run dev` talks to a running gateway (default: the local webchat port).
  server: {
    proxy: {
      "/api": {
        target: process.env.LOCALAGENT_URL ?? "http://127.0.0.1:18791",
        ws: true,
      },
    },
  },
});
