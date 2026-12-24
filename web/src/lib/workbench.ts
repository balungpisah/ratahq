import { useEffect, useState } from "react";

/**
 * Whether this address serves the demo workbench. The public site and the private one are the same
 * shell behind an edge that keeps `/workbench` off the public name, so only asking can tell.
 */
export function useWorkbenchServed(): boolean {
  const [served, setServed] = useState(false);
  useEffect(() => {
    let current = true;
    fetch("/workbench", { credentials: "same-origin", redirect: "error" }).then(
      (response) => {
        if (current) setServed(response.ok);
      },
      () => {},
    );
    return () => {
      current = false;
    };
  }, []);
  return served;
}
