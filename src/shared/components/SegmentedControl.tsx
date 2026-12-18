import { motion } from "framer-motion";
import { SPRING_SNAPPY } from "../motion";

export interface SegmentedOption<T extends string> {
  value: T;
  label: string;
}

interface SegmentedControlProps<T extends string> {
  options: SegmentedOption<T>[];
  value: T;
  onChange: (value: T) => void;
  layoutId: string;
  compact?: boolean;
}

export function SegmentedControl<T extends string>({
  options,
  value,
  onChange,
  layoutId,
  compact = false,
}: SegmentedControlProps<T>) {
  return (
    <div className="fb-glass-pill inline-flex items-center rounded-full p-[3px]">
      {options.map((opt) => {
        const active = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            onClick={() => onChange(opt.value)}
            className={`fb-pressable relative cursor-pointer rounded-full font-medium transition-colors ${
              compact ? "px-2.5 py-1 text-[11.5px]" : "px-3.5 py-1 text-[12.5px]"
            }`}
            style={{
              color: active
                ? "var(--fb-text-primary)"
                : "var(--fb-text-secondary)",
            }}
          >
            {active && (
              <motion.span
                layoutId={layoutId}
                transition={SPRING_SNAPPY}
                className="absolute inset-0 rounded-full"
                style={{
                  background: "var(--fb-pill-active)",
                  boxShadow:
                    "0 2px 8px rgba(15, 23, 42, 0.1), inset 0 1px 0 rgba(255, 255, 255, 1)",
                }}
              />
            )}
            <span className="relative z-10">{opt.label}</span>
          </button>
        );
      })}
    </div>
  );
}
