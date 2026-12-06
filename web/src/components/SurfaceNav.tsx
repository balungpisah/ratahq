import React from "react";

export type SurfaceName = "Home" | "Workbench" | "Join" | "Console" | "Operator" | "Me";

const SHELL_NAV_ITEMS: ReadonlyArray<{ name: Exclude<SurfaceName, "Me">; href: string }> = [
  { name: "Home", href: "/" },
  { name: "Workbench", href: "/workbench" },
  { name: "Join", href: "/join" },
  { name: "Console", href: "/consumer" },
  { name: "Operator", href: "/operator" },
];

export interface SurfaceNavProps {
  current: SurfaceName;
  rightSlot?: React.ReactNode;
}

/**
 * Shared accessible navigation bar.
 * Renders `<span aria-current="page">` for the active surface and `<a href>` for siblings.
 * On `/me` (origin-isolated on `ratahq-api`), renders only the personal ledger identity.
 */
export function SurfaceNav({ current, rightSlot }: SurfaceNavProps) {
  return (
    <header className="topbar">
      <div className="topbar-inner">
        <div className="row">
          <a className="brand" href={current === "Me" ? "/me" : "/"}>
            <span className="brand-mark" aria-hidden="true">
              R
            </span>
            <span>RataHQ</span>
          </a>
          {current === "Me" ? (
            <nav className="surface-nav" aria-label="Personal ledger navigation">
              <span aria-current="page">Personal Ledger (/me)</span>
            </nav>
          ) : (
            <nav className="surface-nav" aria-label="Primary surfaces">
              {SHELL_NAV_ITEMS.map((item) =>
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
