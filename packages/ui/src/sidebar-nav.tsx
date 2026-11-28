import { ChevronDown, ChevronRight, Circle } from "lucide-react";
import type { KeyboardEvent } from "react";
import { cn } from "./cn";
import type { NavBlock, NavEntry } from "./module-ui";
import { focusRing } from "./styles";

const itemClass = `flex h-7 w-full items-center gap-2 rounded-md px-2 text-left text-body transition-colors ${focusRing}`;

/** Vertical page navigation. Up and Down move focus, Enter selects. Group headings collapse. */
export function SidebarNav({
  blocks,
  activeKey,
  collapsedGroups,
  onToggleGroup,
  onSelect,
}: {
  blocks: NavBlock[];
  activeKey: string | null;
  collapsedGroups: Record<string, boolean>;
  onToggleGroup: (group: string) => void;
  onSelect: (entry: NavEntry) => void;
}) {
  function onKeyDown(e: KeyboardEvent<HTMLElement>) {
    const items = Array.from(e.currentTarget.querySelectorAll<HTMLElement>("[data-nav-item]"));
    const i = items.indexOf(document.activeElement as HTMLElement);
    let next = -1;
    if (e.key === "ArrowDown") next = i < 0 ? 0 : Math.min(items.length - 1, i + 1);
    else if (e.key === "ArrowUp") next = i < 0 ? items.length - 1 : Math.max(0, i - 1);
    else if (e.key === "Home") next = 0;
    else if (e.key === "End") next = items.length - 1;
    if (next < 0) return;
    e.preventDefault();
    items[next]?.focus();
  }

  return (
    <nav aria-label="Pages" onKeyDown={onKeyDown} className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-2 py-1">
      {blocks.map((block, blockIndex) => {
        const collapsed = block.group !== null && collapsedGroups[block.group] === true;
        return (
          // Ungrouped pages can form more than one block (before and after a group).
          <div key={`${blockIndex}:${block.group ?? ""}`} className="flex flex-col gap-0.5">
            {block.group !== null && (
              <button
                type="button"
                data-nav-item
                aria-expanded={!collapsed}
                onClick={() => onToggleGroup(block.group!)}
                className={cn(itemClass, "h-6 gap-1 text-label font-medium text-fg-muted hover:text-fg")}
              >
                {collapsed ? <ChevronRight aria-hidden size={13} /> : <ChevronDown aria-hidden size={13} />}
                {block.group}
              </button>
            )}
            {!collapsed &&
              block.entries.map((entry) => {
                const Icon = entry.icon ?? Circle;
                const active = entry.key === activeKey;
                return (
                  <button
                    key={entry.key}
                    type="button"
                    data-nav-item
                    aria-current={active ? "page" : undefined}
                    onClick={() => onSelect(entry)}
                    className={cn(itemClass, block.group !== null && "pl-5", active ? "bg-hover text-fg" : "text-fg-muted hover:bg-hover hover:text-fg")}
                  >
                    <Icon aria-hidden size={15} className="shrink-0" />
                    <span className="truncate">{entry.title}</span>
                  </button>
                );
              })}
          </div>
        );
      })}
    </nav>
  );
}
