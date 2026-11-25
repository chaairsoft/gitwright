import ReactDOM from "react-dom/client";
import App from "./App";
import { TooltipProvider } from "@/components/ui/tooltip";
import { initPrefs } from "./lib/prefs";
import "@fontsource-variable/inter";
import "@fontsource-variable/source-sans-3";
import "@fontsource-variable/noto-sans-arabic";
import "@fontsource-variable/cairo";
import "@fontsource/ibm-plex-sans-arabic/400.css";
import "@fontsource/ibm-plex-sans-arabic/500.css";
import "@fontsource/ibm-plex-sans-arabic/600.css";
import "@fontsource-variable/jetbrains-mono";
import "@fontsource-variable/fira-code";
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
