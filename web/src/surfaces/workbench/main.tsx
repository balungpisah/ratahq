import "../../styles/base.css";
import React from "react";
import { createRoot } from "react-dom/client";
import { WorkbenchApp } from "./WorkbenchApp";

const rootEl = document.getElementById("root");
if (rootEl) {
  createRoot(rootEl).render(
    <React.StrictMode>
      <WorkbenchApp />
    </React.StrictMode>,
  );
}
