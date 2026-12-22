import { createRoot } from "react-dom/client";
import { App } from "./App";
import { receive } from "./kit/ipc";
import "./app.css";

declare global {
  interface Window {
    __lapiReceive?: typeof receive;
    __lapiProgress?: (ev: { pct?: number; text?: string }) => void;
  }
}
window.__lapiReceive = receive;
createRoot(document.getElementById("root")!).render(<App />);
