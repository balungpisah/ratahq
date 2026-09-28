# visual acceptance gates

- [x] visual-1: Five surfaces share refined dark teal responsive readable accessible system
  EVIDENCE: `engine/ratahq-shell/static/app.css` establishes the shared dark teal tokens, lifted secondary text contrast, visible focus ring, 44px controls, reduced-motion handling, and responsive surface/navigation primitives. Parent final layout.py verified all five surfaces; axe scans report zero violations. Operator gradient/clipped text contrast was independently calculated at >=5.15:1.
  CHECK: python3 audit/2026-09-28/browser-remediation/layout.py --axe /tmp/ratahq-browser-axe/package/axe.min.js && echo VISUAL_LAYOUT_CHECK_OK
  EXPECT: VISUAL_LAYOUT_CHECK_OK

- [x] visual-2: Landing and public navigation communicate truthful supported paths
  EVIDENCE: `engine/ratahq-shell/static/landing.html` removes the public `/workbench` links, labels the record as illustrative demo data, adds a direct `/join#status` applicant-status entrypoint, and links only to `/join`, `/consumer`, or an in-page section. GhostChrome content extraction confirms no `/workbench` href or “exactly as the API returns it” claim remains.
  CHECK: if rg -n 'href="/workbench"|Explore the workbench|exactly as the API' engine/ratahq-shell/static/landing.html; then exit 1; else echo PUBLIC_NAVIGATION_CHECK_OK; fi
  EXPECT: PUBLIC_NAVIGATION_CHECK_OK

- [x] visual-3: 320px through1920px and200 percent zoom visual checks recorded
  EVIDENCE: `evidence/visual/responsive-checks.json` and its six landing viewport screenshots record 320, 390, 768, 1366, 1920 CSS-pixel checks plus the 683px equivalent viewport for 200% of 1366. Each landing measurement reports document scroll width equal to viewport width; parent evidence/responsive-layout.json and css-zoom-*.json extend the check to all five final surfaces. This is CSS enlargement/reflow, not native browser zoom or a screen-reader claim.
  CHECK: python3 audit/2026-09-28/browser-remediation/layout.py --axe /tmp/ratahq-browser-axe/package/axe.min.js && echo VISUAL_LAYOUT_CHECK_OK
  EXPECT: VISUAL_LAYOUT_CHECK_OK
