import { createRoot } from "react-dom/client";
import { receive } from "../kit/ipc";
import { App } from "./App";
import "./mobile.css";

Object.assign(window, { __lapiReceive: receive });
createRoot(document.getElementById("root")!).render(<App />);
