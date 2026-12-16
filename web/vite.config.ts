import adapter from "@sveltejs/adapter-static";
import { sveltekit } from "@sveltejs/kit/vite";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [
    tailwindcss(),
    sveltekit({
      adapter: adapter({
        pages: "../build/web",
        assets: "../build/web",
        fallback: "index.html",
        precompress: false,
      }),
      serviceWorker: { register: false },
    }),
  ],
  // Bundle shared UI modules together instead of fetching dozens of tiny chunks.
  build: {
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [
            {
              name: "vendor",
              test: /node_modules/,
              minShareCount: 3,
              priority: 1,
            },
            { name: "shared", minShareCount: 3 },
          ],
        },
      },
    },
  },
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
