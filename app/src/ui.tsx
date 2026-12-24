import type { LucideIcon } from "lucide-react";
import type { ComponentProps } from "react";

type IconButtonProps = Omit<ComponentProps<"button">, "children"> & {
  icon: LucideIcon;
  /** Read by screen readers, and shown as the tooltip unless there's a `title`. */
  label: string;
};

export function IconButton({ icon: Icon, label, className = "", ...rest }: IconButtonProps) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      className={`grid size-9 shrink-0 place-items-center rounded-lg enabled:hover:bg-white/10 disabled:opacity-40 ${className}`}
      {...rest}
    >
      <Icon size={19} strokeWidth={1.8} aria-hidden />
    </button>
  );
}

/** The hint is the option's tooltip. */
export type Options = readonly (readonly [id: string, name: string, hint?: string])[];

type SelectProps = ComponentProps<"select"> & { options: Options };

export function Select({ options, className = "", ...rest }: SelectProps) {
  return (
    <select
      className={`rounded-lg px-2 py-1.5 enabled:hover:bg-white/10 disabled:opacity-40 ${className}`}
      {...rest}
    >
      {options.map(([id, name, hint]) => (
        <option key={id} value={id} title={hint} className="bg-menu text-ink">
          {name}
        </option>
      ))}
    </select>
  );
}

export const button =
  "rounded-lg border border-line px-3 py-1.5 enabled:hover:bg-white/10 disabled:opacity-40";
export const primaryButton =
  "rounded-lg bg-accent px-3 py-1.5 font-medium text-black enabled:hover:brightness-110 disabled:opacity-40";
