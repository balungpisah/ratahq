import "../../styles/base.css";
import React from "react";
import { createRoot } from "react-dom/client";
import { LandingApp } from "./LandingApp";

const rootEl = document.getElementById("root");
if (rootEl) {
  createRoot(rootEl).render(
    <React.StrictMode>
      <LandingApp />
    </React.StrictMode>,
  );
}
