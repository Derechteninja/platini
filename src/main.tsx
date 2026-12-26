import { createRoot } from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { lazy } from "react";
import App from "./App";
import Hud from "./Hud";
import Overlay from "./Overlay";
import "./style.css";

const Showcase = lazy(() => import("./showcase/Showcase"));

const label = getCurrentWindow().label;
if (label === "hud" || label === "overlay") {
  document.title = label === "hud" ? "Platini HUD" : "Platini Overlay";
  document.documentElement.classList.add("overlay");
}

createRoot(document.getElementById("root")!).render(label === "hud" ? <Hud /> : label === "overlay" ? <Overlay /> : label === "showcase" ? <Showcase /> : <App />);
