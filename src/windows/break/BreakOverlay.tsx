import { Image, Pause, Play, SkipForward, X } from "lucide-react";
import { AnimatePresence, motion } from "framer-motion";
import { useCallback, useEffect, useState } from "react";
import { api } from "../../shared/api";
import { AnimatedClock } from "../../shared/components/AnimatedClock";
import { PHASE_META, SPRING_SETTLE } from "../../shared/motion";
import type { AppSnapshot } from "../../shared/types";

interface BreakOverlayProps {
  snapshot: AppSnapshot;
  onSnapshot: (snap: AppSnapshot) => void;
}

const bgUrlCache = new Map<string, string>();
const REVEAL_EASE = [0.16, 1, 0.3, 1] as const;

async function ensureBgDecoded(id: string): Promise<string | null> {
  let url = bgUrlCache.get(id);
  if (!url) {
    try {
      url = await api.breakBgReadDataUrl(id);
      if (url) bgUrlCache.set(id, url);
    } catch {
      return null;
    }
  }
  if (!url) return null;

  const img = new window.Image();
  img.src = url;
  try {
    await img.decode();
  } catch {
    // Fallback cleanly if decode is unavailable
  }
  return url;
}

export function BreakOverlay({ snapshot, onSnapshot }: BreakOverlayProps) {
  const { timer, active_break_bg_id, break_backgrounds } = snapshot;
  const isBreakPhase =
    timer.phase === "short_break" || timer.phase === "long_break";
  const meta = PHASE_META[isBreakPhase ? timer.phase : "short_break"];
  const selectedBgs = break_backgrounds.filter((b) => b.selected);

  const [bgDataUrl, setBgDataUrl] = useState<string | null>(() =>
    active_break_bg_id ? (bgUrlCache.get(active_break_bg_id) ?? null) : null,
  );
  const [openKey, setOpenKey] = useState(1);
  const [closing, setClosing] = useState(false);

  // Replay smooth entrance animation whenever Rust shows the fullscreen window
  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    void api.listenBreakOverlayOpened(() => {
      if (!active) return;
      setClosing(false);
      setOpenKey((k) => k + 1);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  // Load & pre-decode active image and warm up the next image in sequence
  useEffect(() => {
    let cancelled = false;
    if (!active_break_bg_id) {
      setBgDataUrl(null);
      return;
    }

    void ensureBgDecoded(active_break_bg_id).then((url) => {
      if (!cancelled) {
        setBgDataUrl(url);
      }
    });

    if (selectedBgs.length > 1) {
      const idx = selectedBgs.findIndex((b) => b.id === active_break_bg_id);
      if (idx >= 0) {
        const nextBg = selectedBgs[(idx + 1) % selectedBgs.length];
        void ensureBgDecoded(nextBg.id);
      }
    }

    return () => {
      cancelled = true;
    };
  }, [active_break_bg_id, selectedBgs]);

  const requestClose = useCallback(() => {
    if (closing) return;
    setClosing(true);
    window.setTimeout(() => {
      void api.breakOverlayHide().finally(() => {
        setClosing(false);
      });
    }, 160);
  }, [closing]);

  useEffect(() => {
    const onKeyDown = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") {
        requestClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [requestClose]);

  const toggleRun = async () => {
    const next =
      timer.status === "running"
        ? await api.timerPause()
        : await api.timerStart();
    onSnapshot(next);
  };

  const handleSkipBreak = async () => {
    onSnapshot(await api.timerSkip());
    requestClose();
  };

  return (
    <motion.div
      key={openKey}
      initial={{ opacity: 0 }}
      animate={{ opacity: closing ? 0 : 1 }}
      transition={{ duration: closing ? 0.16 : 0.28, ease: REVEAL_EASE }}
      className="relative flex h-full w-full items-center justify-center overflow-hidden bg-[#eef3fb] will-change-[opacity]"
    >
      {/* Background Layer: Pre-decoded Fullscreen Image or Soft Mesh Gradient */}
      <AnimatePresence mode="sync">
        {bgDataUrl ? (
          <motion.img
            key={active_break_bg_id}
            src={bgDataUrl}
            alt="休息背景"
            initial={{ opacity: 0, scale: 1.03 }}
            animate={{ opacity: 1, scale: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.42, ease: REVEAL_EASE }}
            className="absolute inset-0 h-full w-full object-cover will-change-transform"
          />
        ) : (
          <motion.div
            key="fallback-mesh"
            initial={{ opacity: 0, scale: 1.02 }}
            animate={{ opacity: 1, scale: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.36, ease: REVEAL_EASE }}
            className="absolute inset-0 will-change-transform"
            style={{
              background:
                "radial-gradient(90% 80% at 18% 12%, rgba(168, 212, 255, 0.85) 0%, rgba(255, 255, 255, 0) 60%), radial-gradient(85% 75% at 86% 85%, rgba(187, 239, 210, 0.72) 0%, rgba(255, 255, 255, 0) 58%), linear-gradient(145deg, #f4f8ff 0%, #e8f1ff 50%, #edf6f3 100%)",
            }}
          />
        )}
      </AnimatePresence>

      {/* Lightweight Gradient Scrim (zero expensive fullscreen blur) */}
      <div
        className={`pointer-events-none absolute inset-0 ${
          bgDataUrl
            ? "bg-gradient-to-b from-slate-950/22 via-slate-950/30 to-slate-950/42"
            : "bg-white/10"
        }`}
      />

      {/* Centered Liquid Glass Reminder Card */}
      <motion.div
        initial={{ opacity: 0, scale: 0.94, y: 14 }}
        animate={{
          opacity: closing ? 0 : 1,
          scale: closing ? 0.96 : 1,
          y: closing ? 8 : 0,
        }}
        transition={
          closing ? { duration: 0.15, ease: REVEAL_EASE } : { ...SPRING_SETTLE, delay: 0.05 }
        }
        className="fb-card relative z-10 flex w-[420px] flex-col items-center rounded-[28px] px-8 py-9 text-center shadow-[0_28px_72px_-16px_rgba(15,23,42,0.32)] will-change-transform"
      >
        <span
          className="rounded-full px-3 py-1 text-[12px] font-semibold"
          style={{
            backgroundColor: meta.badgeBg,
            color: meta.badgeText,
          }}
        >
          {isBreakPhase ? meta.label : "全屏预览"}
        </span>

        <h1 className="mt-4 text-[26px] font-semibold tracking-[-0.025em]">
          休息一下
        </h1>
        <p
          className="mt-1 text-[13.5px]"
          style={{ color: "var(--fb-text-secondary)" }}
        >
          远眺窗外，放松肩颈与双眼
        </p>

        <AnimatedClock
          seconds={timer.remaining_seconds}
          className="my-7 text-[64px] font-semibold"
        />

        <div className="flex items-center gap-3">
          {isBreakPhase ? (
            <>
              <button
                type="button"
                onClick={toggleRun}
                className="fb-pressable flex h-11 min-w-[132px] cursor-pointer items-center justify-center gap-2 rounded-full px-5 text-[14px] font-semibold text-white shadow-[0_8px_22px_-6px_rgba(40,205,65,0.48)]"
                style={{ backgroundColor: meta.accent }}
              >
                {timer.status === "running" ? (
                  <>
                    <Pause size={15} fill="currentColor" />
                    <span>暂停休息</span>
                  </>
                ) : (
                  <>
                    <Play size={15} fill="currentColor" />
                    <span>开始休息</span>
                  </>
                )}
              </button>

              <button
                type="button"
                onClick={() => void handleSkipBreak()}
                className="fb-pressable fb-glass-pill flex h-11 cursor-pointer items-center gap-1.5 rounded-full px-4 text-[13px] font-medium"
                style={{ color: "var(--fb-text-primary)" }}
              >
                <SkipForward size={14} />
                <span>跳过</span>
              </button>
            </>
          ) : (
            <button
              type="button"
              onClick={requestClose}
              className="fb-pressable flex h-11 min-w-[136px] cursor-pointer items-center justify-center gap-2 rounded-full px-6 text-[14px] font-semibold text-white shadow-sm"
              style={{ backgroundColor: "var(--fb-accent-focus)" }}
            >
              <span>关闭预览</span>
            </button>
          )}
        </div>
      </motion.div>

      {/* Bottom-Right Subtle Controls */}
      <motion.div
        initial={{ opacity: 0, y: 8 }}
        animate={{ opacity: closing ? 0 : 1, y: closing ? 6 : 0 }}
        transition={
          closing ? { duration: 0.14 } : { duration: 0.28, delay: 0.1, ease: REVEAL_EASE }
        }
        className="absolute bottom-6 right-6 z-10 flex items-center gap-2"
      >
        {selectedBgs.length > 1 && (
          <button
            type="button"
            onClick={async () => onSnapshot(await api.breakBgNext())}
            className="fb-pressable fb-glass-pill inline-flex cursor-pointer items-center gap-1.5 rounded-full px-3.5 py-1.5 text-[12px] font-medium"
            style={{ color: "var(--fb-text-primary)" }}
          >
            <Image size={13} />
            <span>换一张</span>
          </button>
        )}

        <button
          type="button"
          onClick={requestClose}
          className="fb-pressable fb-glass-pill inline-flex cursor-pointer items-center gap-1.5 rounded-full px-3.5 py-1.5 text-[12px] font-medium"
          style={{ color: "var(--fb-text-secondary)" }}
        >
          <X size={13} />
          <span>退出全屏 (Esc)</span>
        </button>
      </motion.div>
    </motion.div>
  );
}
