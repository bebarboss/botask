import React from "react";
import ReactDOM from "react-dom/client";
// Fonts are bundled into the app — never loaded from the internet.
import "@fontsource/ibm-plex-sans-thai/400.css";
import "@fontsource/ibm-plex-sans-thai/500.css";
import "@fontsource/ibm-plex-sans-thai/600.css";
import "@fontsource/ibm-plex-mono/400.css";
import "@fontsource/ibm-plex-mono/500.css";
import "./styles/theme.css";
import App from "./App";

// "#print" = the hidden window Rust uses for HTML → PDF: fonts only, no app.
if (location.hash !== "#print")
  ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
