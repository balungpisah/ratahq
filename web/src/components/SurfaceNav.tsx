import React from "react";

export type SurfaceName = "Home" | "Workbench" | "Join" | "Console" | "Operator" | "Me";

/** Each of these is the only page its process serves, so it links to no other. */
const LONE_SURFACES: Partial<Record<SurfaceName, { href: string; label: string; nav: string }>> = {
  Me: { href: "/me", label: "Personal Ledger (/me)", nav: "Personal ledger navigation" },
  Operator: { href: "/operator", label: "Operator", nav: "Operator console navigation" },
};

const SHELL_NAV_ITEMS: ReadonlyArray<{ name: SurfaceName; href: string }> = [
  { name: "Home", href: "/" },
  { name: "Workbench", href: "/workbench" },
  { name: "Join", href: "/join" },
  { name: "Console", href: "/consumer" },
];

export interface SurfaceNavProps {
  current: SurfaceName;
  /** Link to the workbench: only where `useWorkbenchServed` found it. */
  workbench?: boolean;
  rightSlot?: React.ReactNode;
}

/**
 * Shared accessible navigation bar.
 * Renders `<span aria-current="page">` for the active surface and `<a href>` for siblings.
 * `/me` (on `ratahq-api`) and `/operator` (a shell without the public pages) name only themselves.
 */
export function SurfaceNav({ current, workbench = false, rightSlot }: SurfaceNavProps) {
  const lone = LONE_SURFACES[current];
  const items = SHELL_NAV_ITEMS.filter(
    (item) => item.name !== "Workbench" || workbench || current === "Workbench",
  );
  return (
    <header className="topbar">
      <div className="topbar-inner">
        <div className="row">
          <a className="brand" href={lone?.href ?? "/"}>
            <span className="brand-mark" aria-hidden="true">
              R
            </span>
            <span>RataHQ</span>
          </a>
          {lone ? (
            <nav className="surface-nav" aria-label={lone.nav}>
              <span aria-current="page">{lone.label}</span>
            </nav>
          ) : (
            <nav className="surface-nav" aria-label="Primary surfaces">
              {items.map((item) =>
                item.name === current ? (
                  <span key={item.name} aria-current="page">
                    {item.name}
                  </span>
                ) : (
                  <a key={item.name} href={item.href}>
                    {item.name}
                  </a>
                ),
              )}
            </nav>
          )}
        </div>
        {rightSlot ? <div className="topbar-actions">{rightSlot}</div> : null}
      </div>
    </header>
  );
}
