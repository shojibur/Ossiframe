import { ChevronDown } from "lucide-react";
import { forwardRef, useId, type InputHTMLAttributes, type ReactNode, type SelectHTMLAttributes, type TextareaHTMLAttributes } from "react";
import { cn } from "./cn";
import { disabled, focusRing } from "./styles";

const control = `w-full rounded-md border border-border-strong bg-surface text-body text-fg placeholder:text-fg-faint aria-invalid:border-danger ${focusRing} ${disabled}`;

export const Input = forwardRef<HTMLInputElement, InputHTMLAttributes<HTMLInputElement>>(function Input({ className, ...props }, ref) {
  // Values here are identifiers, hosts and paths: no automatic capitals or corrections.
  return <input ref={ref} className={cn(control, "h-7 px-2", className)} autoCapitalize="off" autoCorrect="off" spellCheck={false} {...props} />;
});

export const Textarea = forwardRef<HTMLTextAreaElement, TextareaHTMLAttributes<HTMLTextAreaElement>>(function Textarea(
  { className, ...props },
  ref,
) {
  return <textarea ref={ref} className={cn(control, "min-h-16 px-2 py-1.5", className)} {...props} />;
});

/** Native select with the shared look. Pass `<option>` children. */
export const Select = forwardRef<HTMLSelectElement, SelectHTMLAttributes<HTMLSelectElement>>(function Select(
  { className, children, ...props },
  ref,
) {
  return (
    <span className="relative inline-flex w-full">
      <select ref={ref} className={cn(control, "h-7 appearance-none pr-7 pl-2", className)} {...props}>
        {children}
      </select>
      <ChevronDown aria-hidden size={14} className="pointer-events-none absolute top-1/2 right-2 -translate-y-1/2 text-fg-muted" />
    </span>
  );
});

export interface CheckboxProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "type"> {
  /** Visible label. Without it, give the checkbox an aria-label. */
  label?: ReactNode;
}

export const Checkbox = forwardRef<HTMLInputElement, CheckboxProps>(function Checkbox({ label, className, ...props }, ref) {
  // Drawn by `.oss-checkbox` in theme.css with tokens, so it looks the same in light and dark.
  const box = (
    <input
      ref={ref}
      type="checkbox"
      className={cn("oss-checkbox", focusRing, disabled, className)}
      {...props}
    />
  );
  if (label === undefined) return box;
  return (
    <label className="inline-flex items-center gap-2 text-body text-fg">
      {box}
      {label}
    </label>
  );
});

interface FieldProps {
  label: string;
  error?: string | undefined;
  hint?: ReactNode;
  children: (props: { id: string; "aria-invalid": boolean; "aria-describedby"?: string }) => ReactNode;
}

/** Label, control and an error message linked for screen readers. */
export function Field({ label, error, hint, children }: FieldProps) {
  const id = useId();
  const errId = `${id}-error`;
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="text-label font-medium text-fg-muted">
        {label}
      </label>
      {children({ id, "aria-invalid": Boolean(error), ...(error ? { "aria-describedby": errId } : {}) })}
      {hint && !error && <p className="text-label text-fg-muted">{hint}</p>}
      {error && (
        <p id={errId} className="text-label text-danger">
          {error}
        </p>
      )}
    </div>
  );
}
