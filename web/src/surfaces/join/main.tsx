import "../../styles/base.css";
import React from "react";
import { createRoot } from "react-dom/client";
import { JoinApp } from "./JoinApp";

const rootEl = document.getElementById("root");
if (rootEl) {
  createRoot(rootEl).render(
    <React.StrictMode>
      <JoinApp />
    </React.StrictMode>,
  );
}
