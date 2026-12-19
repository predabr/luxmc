import { defineConfig } from "vite";
import { sveltekit } from "@sveltejs/kit/vite";
import adapter from "@sveltejs/adapter-static";
import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";
import process from "node:process";

const host = process.env.TAURI_DEV_HOST;
let serverBuild = false;

// https://vite.dev/config/
export default defineConfig(({ isSsrBuild, mode }) => ({
  plugins: [
    sveltekit({
      preprocess: vitePreprocess(),
      adapter: adapter({
        fallback: "index.html",
      }),
      paths: {
        relative: true,
      },
      alias: {
        $lib: "src/lib",
      },
    }),
    {
      name: "luxmc-runtime-chunks",
      configResolved(config) {
        serverBuild = Boolean(config.build.ssr);
      },
    },
  ],

  optimizeDeps: {
    include: [
      "@tauri-apps/api/app",
      "@tauri-apps/api/core",
      "@tauri-apps/api/event",
      "@tauri-apps/api/window",
      "@tauri-apps/plugin-dialog",
      "@tauri-apps/plugin-opener",
      "@tauri-apps/plugin-store",
      "@panzoom/panzoom",
      "zod",
      "bits-ui",
      "@tanstack/svelte-virtual",
      "clsx",
      "tailwind-merge",
      "tailwind-variants",
      "lucide-svelte",
      "marked",
      "gifuct-js",
      "gifenc",
      "dompurify",
      ...(mode === "browser-test"
        ? [
            "@codemirror/state",
            "@vibrant/core",
            "@vibrant/generator-default",
            "@vibrant/image-browser",
            "@vibrant/quantizer-mmcq",
            "codemirror",
            "diff",
            "idb-keyval",
            "qrcode",
            "wavesurfer.js",
            "canvas-confetti",
            "skinview3d",
            "three",
          ]
        : []),
    ],
    noDiscovery: mode === "browser-test",
    exclude: ["svelte-sonner"],
    holdUntilCrawlEnd: true,
  },

  ssr: { noExternal: ["@panzoom/panzoom", "wavesurfer.js", "codemirror", "@codemirror/state"] },
  clearScreen: false,
  build: {
    target: ["es2021", "chrome100", "safari14"],
    chunkSizeWarningLimit: 550,
    rolldownOptions: isSsrBuild
      ? {}
      : {
          output: {
            manualChunks(id) {
              if (serverBuild) return;
              if (/\/node_modules\/(?:@codemirror|codemirror|@lezer)\//.test(id)) return "editor-runtime";
              if (/\/node_modules\/(?:three|skinview3d)\//.test(id)) return "skin3d-runtime";
              if (/\/node_modules\/wavesurfer\.js\//.test(id)) return "audio-runtime";
              if (/\/node_modules\/@vibrant\//.test(id)) return "vibrant-runtime";
              if (/\/node_modules\/canvas-confetti\//.test(id)) return "confetti-runtime";
              if (/\/node_modules\/(?:marked|dompurify)\//.test(id)) return "markdown-runtime";
              if (/\/node_modules\/(?:bits-ui|tailwind-variants|clsx|tailwind-merge)\//.test(id)) return "ui-primitives";
            },
          },
        },
    minify: !process.env.TAURI_ENV_DEBUG,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },
  server: {
    port: 1420,
    strictPort: true,
    host: host || "127.0.0.1",
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
          overlay: false,
        }
      : {
          overlay: false,
        },
    watch: {
      ignored: ["**/src-tauri/**", "**/release-windows/**", "**/release-electron/**", "**/build/**"],
    },
  },
}));
