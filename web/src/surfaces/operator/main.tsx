import "../../styles/base.css";
import React from "react";
import { createRoot } from "react-dom/client";
import { OperatorApp } from "./OperatorApp";

const rootEl = document.getElementById("root");
if (rootEl) {
  createRoot(rootEl).render(
    <React.StrictMode>
      <OperatorApp />
    </React.StrictMode>,
  );
}
