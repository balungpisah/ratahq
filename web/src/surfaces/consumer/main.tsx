import "../../styles/base.css";
import React from "react";
import { createRoot } from "react-dom/client";
import { ConsumerApp } from "./ConsumerApp";

const rootEl = document.getElementById("root");
if (rootEl) {
  createRoot(rootEl).render(
    <React.StrictMode>
      <ConsumerApp />
    </React.StrictMode>,
  );
}
