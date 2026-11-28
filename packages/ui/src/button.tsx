import { cva, type VariantProps } from "class-variance-authority";
import { forwardRef, type ButtonHTMLAttributes, type ReactNode } from "react";
import { cn } from "./cn";
import { disabled, focusRing } from "./styles";

const button = cva(
  `inline-flex shrink-0 items-center justify-center gap-1.5 rounded-md border text-body font-medium whitespace-nowrap transition-colors ${focusRing} ${disabled}`,
  {
    variants: {
      variant: {
        primary: "border-transparent bg-accent text-accent-fg hover:bg-accent/90",
        secondary: "border-border-strong bg-raised text-fg hover:bg-hover",
        ghost: "border-transparent text-fg-muted hover:bg-hover hover:text-fg",
        danger: "border-danger bg-transparent text-danger hover:bg-danger/10",
        // Aliases kept so existing callers compile.
        default: "border-transparent bg-accent text-accent-fg hover:bg-accent/90",
        destructive: "border-danger bg-transparent text-danger hover:bg-danger/10",
      },
      size: { md: "h-7 px-2.5", default: "h-7 px-2.5", sm: "h-6 px-2 text-label" },
    },
    defaultVariants: { variant: "primary", size: "md" },
  },
);

export type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & VariantProps<typeof button>;

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button({ className, variant, size, type = "button", ...props }, ref) {
  return <button ref={ref} type={type} className={cn(button({ variant, size }), className)} {...props} />;
});

export interface IconButtonProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, "aria-label" | "title" | "children"> {
  /** Accessible name. Also used as the tooltip. */
  label: string;
  icon: ReactNode;
  size?: "sm" | "md";
}

/** Icon-only button. `label` is required so it always has an accessible name. */
export const IconButton = forwardRef<HTMLButtonElement, IconButtonProps>(function IconButton(
  { label, icon, size = "md", className, type = "button", ...props },
  ref,
) {
  return (
    <button
      ref={ref}
      type={type}
      aria-label={label}
      title={label}
      className={cn(
        `inline-flex shrink-0 items-center justify-center rounded-md text-fg-muted transition-colors hover:bg-hover hover:text-fg ${focusRing} ${disabled}`,
        size === "sm" ? "size-6" : "size-7",
        className,
      )}
      {...props}
    >
      <span aria-hidden className="inline-flex">
        {icon}
      </span>
    </button>
  );
});
