#!/usr/bin/env node
// Verifies that every emitted static HTML document complies with RataHQ's strict CSP:
//   default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; ...
// Fails non-zero on any violation.

import { readFileSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(here, "..", "..");

const targets = [
  {
    path: resolve(repoRoot, "engine/ratahq-shell/static/landing.html"),
    expectedCss: "/static/ratahq.css",
    requiresNoble: false,
  },
  {
    path: resolve(repoRoot, "engine/ratahq-shell/static/workbench.html"),
    expectedCss: "/static/ratahq.css",
    requiresNoble: false,
  },
  {
    path: resolve(repoRoot, "engine/ratahq-shell/static/join.html"),
    expectedCss: "/static/ratahq.css",
    requiresNoble: true,
  },
  {
    path: resolve(repoRoot, "engine/ratahq-shell/static/consumer.html"),
    expectedCss: "/static/ratahq.css",
    requiresNoble: true,
  },
  {
    path: resolve(repoRoot, "engine/ratahq-shell/static/operator.html"),
    expectedCss: "/static/ratahq.css",
    requiresNoble: false,
  },
  {
    path: resolve(repoRoot, "engine/ratahq-api/static/me.html"),
    expectedCss: "/static/me.css",
    requiresNoble: false,
  },
];

const errors = [];

for (const target of targets) {
  let html;
  try {
    html = readFileSync(target.path, "utf8");
  } catch (err) {
    errors.push(`${target.path}: missing file (${err.message})`);
    continue;
  }

  // 1. Must include <meta property="csp-nonce" /> in <head> (without nonce= attribute).
  if (!/<meta\s+property="csp-nonce"\s*\/?>/i.test(html)) {
    errors.push(`${target.path}: missing <meta property="csp-nonce" />`);
  }

  // 2. Must link expected same-origin stylesheet.
  if (!html.includes(`href="${target.expectedCss}"`)) {
    errors.push(`${target.path}: missing stylesheet link ${target.expectedCss}`);
  }

  // 3. Zero inline <style> tags.
  if (/<style\b/i.test(html)) {
    errors.push(`${target.path}: contains forbidden inline <style> tag`);
  }

  // 4. Zero inline style="..." attributes.
  if (/\sstyle\s*=/i.test(html)) {
    errors.push(`${target.path}: contains forbidden inline style="..." attribute`);
  }

  // 5. Every <script> tag must be external same-origin (/static/...) with empty body.
  const scriptRe = /<script\b([^>]*)>([\s\S]*?)<\/script>/gi;
  let match;
  let scriptCount = 0;
  while ((match = scriptRe.exec(html)) !== null) {
    scriptCount += 1;
    const attrs = match[1];
    const body = match[2].trim();
    const srcMatch = /\bsrc="([^"]+)"/i.exec(attrs);
    if (!srcMatch) {
      errors.push(`${target.path}: inline <script> without src= attribute`);
    } else if (!srcMatch[1].startsWith("/static/")) {
      errors.push(`${target.path}: script src must be same-origin /static/*, got ${srcMatch[1]}`);
    }
    if (body.length > 0) {
      errors.push(`${target.path}: <script> tag has non-empty inline body`);
    }
  }
  if (scriptCount === 0) {
    errors.push(`${target.path}: expected at least one external <script> tag`);
  }

  // 6. Zero external http:// or https:// URLs in src= or href= asset attributes.
  const extAssetRe = /<(?:script|link|img)\b[^>]*\b(?:src|href)="https?:\/\//i;
  if (extAssetRe.test(html)) {
    errors.push(`${target.path}: contains external http(s) asset URL`);
  }

  // 7. /join and /consumer must load noble-ed25519.js and signing.js before page bundle.
  if (target.requiresNoble) {
    const nobleIdx = html.indexOf('src="/static/noble-ed25519.js"');
    const signingIdx = html.indexOf('src="/static/signing.js"');
    if (nobleIdx === -1 || signingIdx === -1 || nobleIdx > signingIdx) {
      errors.push(
        `${target.path}: must load /static/noble-ed25519.js before /static/signing.js`,
      );
    }
  }
}

if (errors.length > 0) {
  console.error("CSP verification FAILED:");
  for (const err of errors) {
    console.error(`  - ${err}`);
  }
  process.exit(1);
}

console.log(`CSP verification PASSED for all ${targets.length} emitted HTML documents.`);
