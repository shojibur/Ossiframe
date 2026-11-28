import * as M from "@radix-ui/react-dropdown-menu";
import { Check } from "lucide-react";
import type { ComponentPropsWithoutRef, ReactNode } from "react";
import { cn } from "./cn";

export const Menu = M.Root;
export const MenuTrigger = M.Trigger;
export const MenuRadioGroup = M.RadioGroup;

export function MenuContent({ className, ...props }: ComponentPropsWithoutRef<typeof M.Content>) {
  return (
    <M.Portal>
      <M.Content
        sideOffset={4}
        collisionPadding={8}
        className={cn(
          "z-50 min-w-48 overflow-hidden rounded-md border border-border-strong bg-raised p-1 text-body text-fg shadow-lg",
          className,
        )}
        {...props}
      />
    </M.Portal>
  );
}

const item =
  "flex h-7 cursor-default items-center gap-2 rounded-sm px-2 text-body outline-none select-none data-[disabled]:opacity-50 data-[highlighted]:bg-hover";

export function MenuItem({ className, shortcut, children, ...props }: ComponentPropsWithoutRef<typeof M.Item> & { shortcut?: ReactNode }) {
  return (
    <M.Item className={cn(item, className)} {...props}>
      <span className="flex min-w-0 flex-1 items-center gap-2">{children}</span>
      {shortcut}
    </M.Item>
  );
}

export function MenuRadioItem({ className, children, ...props }: ComponentPropsWithoutRef<typeof M.RadioItem>) {
  return (
    <M.RadioItem className={cn(item, "relative pl-6", className)} {...props}>
      <M.ItemIndicator className="absolute left-2 inline-flex">
        <Check aria-hidden size={13} />
      </M.ItemIndicator>
      {children}
    </M.RadioItem>
  );
}

export function MenuSeparator() {
  return <M.Separator className="my-1 h-px bg-border" />;
}

export function MenuLabel({ children }: { children: ReactNode }) {
  return <M.Label className="px-2 py-1 text-label text-fg-muted">{children}</M.Label>;
}
