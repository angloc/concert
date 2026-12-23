import { readFile, readdir } from "node:fs/promises";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { playwright } from "@vitest/browser-playwright";
import { defineConfig } from "vitest/config";

const root = fileURLToPath(new URL("..", import.meta.url));
const require = createRequire(import.meta.url);
const samples = new Set([
  "src/concert/prosody/editor.js",
  "src/concert/prosody/source.js",
  "src/concert/prosody/source-worker.js",
  "src/concert/prosody/audition.js",
  "src/concert/prosody/performances.js",
  "src/concert/prosody/song.js",
  "crates/room/page.js",
  "crates/room/worker.js",
  "crates/voice/audition.js",
  "crates/voice/worker.js",
]);

export default defineConfig({
  root,
  cacheDir: join(root, "build/javascript-vite"),
  resolve: {
    alias: [
      {
        find: /^@vitest\/coverage-v8$/,
        replacement: require.resolve("@vitest/coverage-v8"),
      },
    ],
  },
  test: {
    allowOnly: false,
    testTimeout: 60000,
    attachmentsDir: "build/javascript-attachments",
    coverage: {
      provider: "v8",
      include: ["**/*.{js,mjs,cjs}"],
      exclude: [
        "film/**",
        "build/**",
        "dist/**",
        "baseline/tests/**",
        ".tools/**",
        ".venv/**",
      ],
      reporter: ["text"],
      reportsDirectory: "build/javascript-coverage",
      thresholds: { statements: 95 },
    },
    projects: [
      {
        extends: true,
        test: {
          name: "node",
          include: ["baseline/tests/*.node.test.js"],
        },
      },
      {
        extends: true,
        root: join(root, "baseline"),
        test: {
          name: "chromium",
          include: ["tests/*.browser.test.js"],
          browser: {
            enabled: true,
            provider: playwright({
              launchOptions: {
                executablePath: process.env.CONCERT_CHROMIUM,
                args: ["--autoplay-policy=no-user-gesture-required"],
              },
            }),
            headless: true,
            instances: [{ browser: "chromium" }],
            commands: {
              source: async (_context, name) => {
                if (!samples.has(name))
                  throw new Error(`Unknown source ${name}`);
                const file = join(root, name);
                return {
                  text: await readFile(file, "utf8"),
                  path: "/@fs" + file,
                };
              },
              bundledEditor: async () => {
                const directory = resolve(
                  process.env.CONCERT_TEST_DIST || "build/verification",
                );
                const pages = (await readdir(directory)).filter((name) =>
                  /^prosody-editor_.+\.html$/.test(name),
                );
                if (pages.length !== 1)
                  throw new Error("Expected one packaged prosody editor");
                return readFile(join(directory, pages[0]), "utf8");
              },
              productionEditor: async () =>
                readFile(join(root, "build/row-home-editor.html"), "utf8"),
            },
          },
        },
      },
    ],
  },
});
