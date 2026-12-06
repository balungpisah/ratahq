import "../../styles/base.css";
import React from "react";
import { createRoot } from "react-dom/client";
import { MeApp } from "./MeApp";

const rootEl = document.getElementById("root");
if (rootEl) {
  createRoot(rootEl).render(
    <React.StrictMode>
      <MeApp />
    </React.StrictMode>,
  );
}
