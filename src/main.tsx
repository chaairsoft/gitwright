import "@fontsource-variable/inter";
import "@fontsource-variable/source-sans-3";
import "@fontsource-variable/noto-sans-arabic";
import "@fontsource-variable/cairo";
import "@fontsource/ibm-plex-sans-arabic/400.css";
import "@fontsource/ibm-plex-sans-arabic/500.css";
import "@fontsource/ibm-plex-sans-arabic/600.css";
import "@fontsource-variable/jetbrains-mono";
import "@fontsource-variable/fira-code";

import ReactDOM from "react-dom/client";
import { DirectionProvider } from "@radix-ui/react-direction";
import App from "./App";
import { TooltipProvider } from "@/components/ui/tooltip";
import { initPrefs, usePrefs } from "@/lib/prefs";
import "./index.css";

initPrefs();

/**
 * Radix primitives (Tabs, DropdownMenu, Tooltip…) default to `ltr` unless a
 * DirectionProvider tells them otherwise. Without it only the text flipped,
 * while tab bars and the settings navigation stayed left-to-right.
 */
function Root() {
  const lang = usePrefs((state) => state.lang);
  return (
    <DirectionProvider dir={lang === "ar" ? "rtl" : "ltr"}>
      <TooltipProvider delayDuration={300}>
        <App />
      </TooltipProvider>
    </DirectionProvider>
  );
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <Root />,
);
