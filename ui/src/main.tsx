import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./components/App";
import { blockContextMenu } from "./contextMenu";
import { languageOf } from "./texts";
import "./panel.css";

blockContextMenu(document);
// Before anything is drawn: it also decides how Chinese, Japanese and Korean are written.
document.documentElement.lang = languageOf(window.location.search);

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
