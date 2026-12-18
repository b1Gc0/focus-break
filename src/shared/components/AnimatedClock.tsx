import { AnimatePresence, motion } from "framer-motion";
import { formatClock } from "../motion";

interface AnimatedClockProps {
  seconds: number;
  className?: string;
}

const DIGIT_EASE = [0.22, 1, 0.36, 1] as const;

export function AnimatedClock({ seconds, className = "" }: AnimatedClockProps) {
  const text = formatClock(seconds);
  const chars = text.split("");

  return (
    <div
      className={`fb-display-clock inline-flex items-center justify-center ${className}`}
      aria-label={text}
    >
      {chars.map((ch, idx) => {
        if (ch === ":") {
          return (
            <span
              key={`sep-${idx}`}
              className="inline-block w-[0.28em] text-center opacity-75"
            >
              :
            </span>
          );
        }
        return (
          <span
            key={`slot-${idx}`}
            className="relative inline-flex h-[1.06em] w-[0.62em] items-center justify-center overflow-hidden"
          >
            <AnimatePresence mode="popLayout" initial={false}>
              <motion.span
                key={`${idx}-${ch}`}
                initial={{ y: "36%", opacity: 0 }}
                animate={{ y: "0%", opacity: 1 }}
                exit={{ y: "-36%", opacity: 0 }}
                transition={{ duration: 0.2, ease: DIGIT_EASE }}
                className="inline-block will-change-transform"
              >
                {ch}
              </motion.span>
            </AnimatePresence>
          </span>
        );
      })}
    </div>
  );
}
