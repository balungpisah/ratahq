#!/usr/bin/env node
// Deterministic multi-target build for RataHQ's clean-cut static assets:
// 1. Standalone IIFE `engine/ratahq-shell/static/signing.js` (globalThis.ratahqSigning)
// 2. Multi-entry shell bundle into `engine/ratahq-shell/static/`:
//    `ratahq.css`, `runtime.js`, `landing.js`, `workbench.js`, `join.js`,
//    `consumer.js`, `operator.js` + strict-CSP HTML documents.
// 3. Origin-isolated `/me` bundle into `engine/ratahq-api/static/`:
//    `me.css`, `me.js`, `me.html`.
// 4. Runs `verify-csp-clean.mjs` to enforce zero CSP violations.

import { build } from "vite";
import react from "@vitejs/plugin-react";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { execFileSync } from "node:child_process";

const here = dirname(fileURLToPath(import.meta.url));
const webRoot = resolve(here, "..");
const repoRoot = resolve(webRoot, "..");
const shellStatic = resolve(repoRoot, "engine/ratahq-shell/static");
const apiStatic = resolve(repoRoot, "engine/ratahq-api/static");

mkdirSync(shellStatic, { recursive: true });
mkdirSync(apiStatic, { recursive: true });

function renderHtml({ title, cssHref, scripts }) {
  const scriptTags = scripts
    .map((s) =>
      s.module
        ? `    <script type="module" src="${s.src}"></script>`
        : `    <script src="${s.src}"></script>`,
    )
    .join("\n");

  return [
    "<!doctype html>",
    '<html lang="en">',
    "  <head>",
    '    <meta charset="utf-8">',
    '    <meta name="viewport" content="width=device-width, initial-scale=1">',
    '    <meta property="csp-nonce" />',
    `    <title>${title}</title>`,
    `    <link rel="stylesheet" href="${cssHref}">`,
    "  </head>",
    "  <body>",
    '    <div id="root"></div>',
    scriptTags,
    "  </body>",
    "</html>",
    "",
  ].join("\n");
}

async function run() {
  // 1. Build standalone IIFE signing.js (compatible with browser <script> and Node vm).
  await build({
    root: webRoot,
    configFile: false,
    logLevel: "warn",
    build: {
      outDir: shellStatic,
      emptyOutDir: false,
      sourcemap: false,
      minify: "esbuild",
      lib: {
        entry: resolve(webRoot, "src/crypto/signing.ts"),
        name: "ratahqSigningModule",
        formats: ["iife"],
        fileName: () => "signing.js",
      },
      rollupOptions: {
        output: {
          extend: true,
        },
      },
    },
  });

  // 2. Build multi-entry shell React surfaces (shared runtime.js + single ratahq.css).
  await build({
    root: webRoot,
    configFile: false,
    logLevel: "warn",
    plugins: [react()],
    base: "/static/",
    build: {
      outDir: shellStatic,
      emptyOutDir: false,
      sourcemap: false,
      minify: "esbuild",
      cssCodeSplit: false,
      assetsDir: "",
      rollupOptions: {
        input: {
          landing: resolve(webRoot, "src/surfaces/landing/main.tsx"),
          workbench: resolve(webRoot, "src/surfaces/workbench/main.tsx"),
          join: resolve(webRoot, "src/surfaces/join/main.tsx"),
          consumer: resolve(webRoot, "src/surfaces/consumer/main.tsx"),
          operator: resolve(webRoot, "src/surfaces/operator/main.tsx"),
        },
        output: {
          format: "es",
          entryFileNames: "[name].js",
          chunkFileNames: "[name].js",
          assetFileNames: (assetInfo) => {
            if (assetInfo.name && assetInfo.name.endsWith(".css")) {
              return "ratahq.css";
            }
            return "[name][extname]";
          },
          manualChunks(id) {
            if (
              id.includes("node_modules") ||
              id.includes("/src/lib/") ||
              id.includes("/src/components/") ||
              id.includes("/src/crypto/") ||
              id.includes("/sdk/typescript/src/")
            ) {
              return "runtime";
            }
            return undefined;
          },
        },
      },
    },
  });

  // Emit strict-CSP shell HTML documents.
  const shellPages = [
    {
      file: "landing.html",
      title: "RataHQ — Scoped Contribution Ledger & Contextual Trust Opinions",
      scripts: [{ src: "/static/landing.js", module: true }],
    },
    {
      file: "workbench.html",
      title: "RataHQ Workbench — Interactive Demo Sandbox",
      scripts: [{ src: "/static/workbench.js", module: true }],
    },
    {
      file: "join.html",
      title: "RataHQ — Request Workload Credential",
      scripts: [
        { src: "/static/noble-ed25519.js", module: false },
        { src: "/static/signing.js", module: false },
        { src: "/static/join.js", module: true },
      ],
    },
    {
      file: "consumer.html",
      title: "RataHQ — Developer Console",
      scripts: [
        { src: "/static/noble-ed25519.js", module: false },
        { src: "/static/signing.js", module: false },
        { src: "/static/consumer.js", module: true },
      ],
    },
    {
      file: "operator.html",
      title: "RataHQ — Operator Console",
      scripts: [{ src: "/static/operator.js", module: true }],
    },
  ];

  for (const page of shellPages) {
    writeFileSync(
      resolve(shellStatic, page.file),
      renderHtml({
        title: page.title,
        cssHref: "/static/ratahq.css",
        scripts: page.scripts,
      }),
      "utf8",
    );
  }

  // 3. Build origin-isolated /me surface for ratahq-api (me.js + me.css + me.html).
  await build({
    root: webRoot,
    configFile: false,
    logLevel: "warn",
    plugins: [react()],
    base: "/static/",
    build: {
      outDir: apiStatic,
      emptyOutDir: false,
      sourcemap: false,
      minify: "esbuild",
      cssCodeSplit: false,
      assetsDir: "",
      rollupOptions: {
        input: {
          me: resolve(webRoot, "src/surfaces/me/main.tsx"),
        },
        output: {
          format: "es",
          entryFileNames: "me.js",
          chunkFileNames: "me-[name].js",
          inlineDynamicImports: true,
          assetFileNames: (assetInfo) => {
            if (assetInfo.name && assetInfo.name.endsWith(".css")) {
              return "me.css";
            }
            return "[name][extname]";
          },
        },
      },
    },
  });

  writeFileSync(
    resolve(apiStatic, "me.html"),
    renderHtml({
      title: "RataHQ — Your Personal Trust Ledger",
      cssHref: "/static/me.css",
      scripts: [{ src: "/static/me.js", module: true }],
    }),
    "utf8",
  );

  // 4. Verify every emitted HTML document passes strict CSP checks.
  execFileSync(process.execPath, [resolve(here, "verify-csp-clean.mjs")], {
    stdio: "inherit",
  });
}

run().catch((err) => {
  console.error(err);
  process.exit(1);
});
