import { useEffect, useRef, useState } from "react";

/**
 * Produces a continuous 60/120fps remaining ratio (0..1) while the timer is running,
 * interpolating smoothly within each 1-second Rust tick without drifting.
 */
export function useSmoothProgress(
  remainingSeconds: number,
  totalSeconds: number,
  isRunning: boolean,
): number {
  const safeTotal = Math.max(1, totalSeconds);
  const anchorRef = useRef<{ secs: number; time: number }>({
    secs: remainingSeconds,
    time: performance.now(),
  });
  const [smoothRemaining, setSmoothRemaining] = useState(remainingSeconds);

  useEffect(() => {
    anchorRef.current = {
      secs: remainingSeconds,
      time: performance.now(),
    };
    setSmoothRemaining(remainingSeconds);
  }, [remainingSeconds, totalSeconds, isRunning]);

  useEffect(() => {
    if (!isRunning) return;
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (reduced) return;

    let rafId = 0;
    const tickFrame = () => {
      const { secs, time } = anchorRef.current;
      const elapsedSec = Math.max(0, (performance.now() - time) / 1000);
      // Clamp within 1 second ahead so a slight timer jitter never leaps backward
      const nextVal = Math.max(Math.max(0, secs - 1), secs - elapsedSec);
      setSmoothRemaining(nextVal);
      rafId = window.requestAnimationFrame(tickFrame);
    };

    rafId = window.requestAnimationFrame(tickFrame);
    return () => window.cancelAnimationFrame(rafId);
  }, [isRunning]);

  return Math.max(0, Math.min(1, smoothRemaining / safeTotal));
}
