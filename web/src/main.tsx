import { createRoot } from "react-dom/client";
import { App } from "./App";
import "./styles/app.css";

// Where the browser is too old for the page, able.js has said so already.
if (!document.documentElement.dataset.fault) createRoot(document.getElementById("root")!).render(<App />);
