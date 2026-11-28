import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import Settings from "./Settings.tsx";
import SwingOverlay from "./SwingOverlay.tsx";
import "./styles.css";

const Root =
  window.location.hash === "#settings"
    ? Settings
    : window.location.hash === "#swing-overlay"
      ? SwingOverlay
      : App;

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <Root />
  </React.StrictMode>
);