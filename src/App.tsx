import { getCurrentWindow } from "@tauri-apps/api/window";
import { MotionConfig } from "framer-motion";
import { useEffect, useState } from "react";
import { api, isTauriRuntime } from "./shared/api";
import { playGentleChime } from "./shared/sound";
import type { AppSnapshot } from "./shared/types";
import { MainWindow } from "./windows/main/MainWindow";
import { TrayPopover } from "./windows/tray/TrayPopover";

function detectWindowMode(): "main" | "tray" {
  const params = new URLSearchParams(window.location.search);
  if (params.get("window") === "tray") return "tray";
  if (params.get("window") === "main") return "main";
  if (isTauriRuntime()) {
    try {
      return getCurrentWindow().label === "tray" ? "tray" : "main";
    } catch {
      return "main";
    }
  }
  return "main";
}

export function App() {
  const [mode] = useState<"main" | "tray">(detectWindowMode);
  const [snapshot, setSnapshot] = useState<AppSnapshot | null>(null);

  useEffect(() => {
    let unlistenState: (() => void) | undefined;
    let unlistenComplete: (() => void) | undefined;
    let active = true;

    void (async () => {
      const initial = await api.getAppState();
      if (!active) return;
      setSnapshot(initial);

      unlistenState = await api.listenState((next) => {
        if (!active) return;
        setSnapshot(next);
      });

      unlistenComplete = await api.listenPhaseComplete(() => {
        if (!active) return;
        setSnapshot((curr) => {
          if (curr?.settings.sound_enabled) {
            playGentleChime();
          }
          return curr;
        });
      });
    })();

    return () => {
      active = false;
      unlistenState?.();
      unlistenComplete?.();
    };
  }, []);

  if (!snapshot) {
    return null;
  }

  return (
    <MotionConfig reducedMotion="user">
      {mode === "tray" ? (
        <TrayPopover snapshot={snapshot} onSnapshot={setSnapshot} />
      ) : (
        <MainWindow snapshot={snapshot} onSnapshot={setSnapshot} />
      )}
    </MotionConfig>
  );
}

export default App;
