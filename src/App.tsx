import { getCurrentWindow } from "@tauri-apps/api/window";
import { MotionConfig } from "framer-motion";
import { useEffect, useState } from "react";
import { api, isTauriRuntime } from "./shared/api";
import type { AppSnapshot } from "./shared/types";
import { BreakOverlay } from "./windows/break/BreakOverlay";
import { MainWindow } from "./windows/main/MainWindow";
import { TrayMenu } from "./windows/tray/TrayMenu";
import { TrayPopover } from "./windows/tray/TrayPopover";

type WindowMode = "main" | "tray" | "tray-menu" | "break";

function detectWindowMode(): WindowMode {
  const params = new URLSearchParams(window.location.search);
  const w = params.get("window");
  if (w === "tray" || w === "tray-menu" || w === "break" || w === "main") {
    return w;
  }
  if (isTauriRuntime()) {
    try {
      const label = getCurrentWindow().label;
      if (label === "tray") return "tray";
      if (label === "tray_menu") return "tray-menu";
      if (label === "break") return "break";
    } catch {
      return "main";
    }
  }
  return "main";
}

export function App() {
  const [mode] = useState<WindowMode>(detectWindowMode);
  const [snapshot, setSnapshot] = useState<AppSnapshot | null>(null);

  useEffect(() => {
    let unlistenState: (() => void) | undefined;
    let active = true;

    void (async () => {
      const initial = await api.getAppState();
      if (!active) return;
      setSnapshot(initial);

      unlistenState = await api.listenState((next) => {
        if (!active) return;
        setSnapshot(next);
      });
    })();

    return () => {
      active = false;
      unlistenState?.();
    };
  }, []);

  if (!snapshot) {
    return null;
  }

  return (
    <MotionConfig reducedMotion="user">
      {mode === "tray" ? (
        <TrayPopover snapshot={snapshot} onSnapshot={setSnapshot} />
      ) : mode === "tray-menu" ? (
        <TrayMenu snapshot={snapshot} onSnapshot={setSnapshot} />
      ) : mode === "break" ? (
        <BreakOverlay snapshot={snapshot} onSnapshot={setSnapshot} />
      ) : (
        <MainWindow snapshot={snapshot} onSnapshot={setSnapshot} />
      )}
    </MotionConfig>
  );
}

export default App;
