import { motion } from "framer-motion";
import { SPRING_SNAPPY } from "../motion";

interface AppleSwitchProps {
  checked: boolean;
  onChange: (next: boolean) => void;
  disabled?: boolean;
  ariaLabel?: string;
}

export function AppleSwitch({
  checked,
  onChange,
  disabled = false,
  ariaLabel,
}: AppleSwitchProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={ariaLabel}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className="fb-pressable relative inline-flex h-[26px] w-[46px] shrink-0 cursor-pointer items-center rounded-full p-[2px] transition-colors duration-200 disabled:cursor-not-allowed disabled:opacity-50"
      style={{
        backgroundColor: checked ? "#30d158" : "rgba(120, 120, 128, 0.28)",
      }}
    >
      <motion.span
        layout
        transition={SPRING_SNAPPY}
        className="h-[22px] w-[22px] rounded-full bg-white shadow-[0_1px_3px_rgba(0,0,0,0.28)]"
        style={{
          marginLeft: checked ? "auto" : 0,
        }}
      />
    </button>
  );
}
