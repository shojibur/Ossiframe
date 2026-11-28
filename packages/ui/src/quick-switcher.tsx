import { useMemo, useState, type KeyboardEvent } from "react";
import type { Server } from "@ossiframe/client";
import { Dialog } from "./dialog";
import { Input } from "./field";
import { cn } from "./cn";

export interface QuickItem {
  id: string;
  kind: "Server" | "Page";
  label: string;
  detail?: string;
  run: () => void;
}

export function serverQuickItems(servers: Server[], onSelect: (id: string) => void): QuickItem[] {
  return servers.map((s) => ({ id: `server:${s.id}`, kind: "Server", label: s.name, detail: s.host, run: () => onSelect(s.id) }));
}

/** Search over servers and the current server's pages. Up/Down move, Enter selects, Esc closes. */
export function QuickSwitcher({ open, onClose, items }: { open: boolean; onClose: () => void; items: QuickItem[] }) {
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()} title="Go to" className="top-[18%] w-[min(480px,92vw)] -translate-y-0 gap-3">
      {open && <Body items={items} onClose={onClose} />}
    </Dialog>
  );
}

function Body({ items, onClose }: { items: QuickItem[]; onClose: () => void }) {
  const [query, setQuery] = useState("");
  const [index, setIndex] = useState(0);
  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    return q ? items.filter((i) => `${i.label} ${i.detail ?? ""}`.toLowerCase().includes(q)) : items;
  }, [items, query]);
  const active = Math.min(index, Math.max(0, shown.length - 1));

  function choose(item: QuickItem | undefined) {
    if (!item) return;
    onClose();
    item.run();
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setIndex(shown.length ? (active + 1) % shown.length : 0);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setIndex(shown.length ? (active - 1 + shown.length) % shown.length : 0);
    } else if (e.key === "Enter") {
      e.preventDefault();
      choose(shown[active]);
    }
  }

  return (
    <div className="flex flex-col gap-2">
      <Input
        autoFocus
        role="combobox"
        aria-expanded="true"
        aria-controls="quick-list"
        aria-activedescendant={shown[active] ? `quick-${shown[active].id}` : undefined}
        aria-label="Search servers and pages"
        placeholder="Search servers and pages"
        value={query}
        onChange={(e) => {
          setQuery(e.target.value);
          setIndex(0);
        }}
        onKeyDown={onKeyDown}
        spellCheck={false}
      />
      <ul id="quick-list" role="listbox" aria-label="Results" className="flex max-h-72 flex-col overflow-y-auto">
        {shown.length === 0 && <li className="px-2 py-2 text-label text-fg-muted">No match.</li>}
        {shown.map((item, i) => (
          <li
            key={item.id}
            id={`quick-${item.id}`}
            role="option"
            aria-selected={i === active}
            onMouseMove={() => setIndex(i)}
            onClick={() => choose(item)}
            className={cn("flex h-8 cursor-default items-center justify-between gap-3 rounded-sm px-2 text-body", i === active && "bg-hover")}
          >
            <span className="flex min-w-0 items-baseline gap-2">
              <span className="truncate text-fg">{item.label}</span>
              {item.detail && <span className="truncate font-mono text-label text-fg-muted">{item.detail}</span>}
            </span>
            <span className="text-label text-fg-muted">{item.kind}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}
