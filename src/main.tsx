import React from "react";
import ReactDOM from "react-dom/client";
import PetWindow from "./windows/pet/PetWindow";
import Settings from "./windows/settings/Settings";
import "./styles/pet.css";
import "./styles/settings.css";

const Root =
  window.location.hash === "#settings"
    ? Settings
    : PetWindow;

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <Root />
  </React.StrictMode>
);