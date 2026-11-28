import { clsx, type ClassValue } from "clsx";
import { extendTailwindMerge } from "tailwind-merge";

/**
 * The type scale in theme.css adds `text-label`, `text-body`, `text-section`,
 * `text-title`, `text-heading` and `text-metric`. Registered as font sizes so `cn()` does not
 * mistake them for text colours and drop, for example, `text-accent-fg`.
 */
const twMerge = extendTailwindMerge({
  extend: {
    theme: {
      text: ["label", "body", "section", "title", "heading", "metric"],
    },
  },
});

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}
