import ReactDOM from "react-dom/client";
import App from "./App";
import { TooltipProvider } from "@/components/ui/tooltip";
import { initPrefs } from "./lib/prefs";
import "./index.css";

async function start() {
  initPrefs();

  // Browser preview (`npm run dev` without Tauri) gets a fixture bridge so the
  // whole UI is explorable. In the Tauri webview this block is never reached.
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
    const { installMockBridge } = await import("./lib/mock-bridge");
    installMockBridge();
  }

  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <TooltipProvider delayDuration={300}>
      <App />
    </TooltipProvider>,
  );
}

start();
