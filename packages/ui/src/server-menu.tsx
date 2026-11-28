import { ChevronsUpDown, Plus, Search } from "lucide-react";
import { useMemo, useRef, useState, type KeyboardEvent } from "react";
import type { Server } from "@ossiframe/client";
import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "./menu";
import { StateBadge } from "./state-badge";
import { focusRing } from "./styles";

/** Server selector: a dropdown with a search box, each server's connection state and Add server. */
export function ServerMenu({
  servers,
  selected,
  busy,
  onSelect,
  onAdd,
}: {
  servers: Server[];
  selected: Server | null;
  busy: Record<string, boolean>;
  onSelect: (id: string) => void;
  onAdd: () => void;
}) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    return q ? servers.filter((s) => s.name.toLowerCase().includes(q) || s.host.toLowerCase().includes(q)) : servers;
  }, [servers, query]);

  function onSearchKey(e: KeyboardEvent<HTMLInputElement>) {
    // The menu would treat letters as type-ahead and move focus away from the search box.
    if (e.key === "Escape") return;
    e.stopPropagation();
    if (e.key === "ArrowDown") {
      e.preventDefault();
      list.current?.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
    } else if (e.key === "Enter" && shown[0]) {
      e.preventDefault();
      setOpen(false);
      onSelect(shown[0].id);
    }
  }

  return (
    <Menu
      open={open}
      onOpenChange={(o) => {
        setOpen(o);
        if (o) {
          setQuery("");
          // The menu focuses itself after it mounts; move focus to the search box once it has.
          window.setTimeout(() => input.current?.focus(), 0);
        }
      }}
    >
      <MenuTrigger
        aria-label="Server selector"
        className={`flex h-9 w-full items-center gap-2 rounded-md border border-border-strong bg-raised px-2 text-left hover:bg-hover ${focusRing}`}
      >
        <span className="flex min-w-0 flex-1 flex-col leading-tight">
          <span className="truncate text-body font-medium text-fg">{selected ? selected.name : "No server"}</span>
          {selected && <span className="truncate font-mono text-[11px] text-fg-muted">{selected.host}</span>}
        </span>
        <ChevronsUpDown aria-hidden size={14} className="shrink-0 text-fg-muted" />
      </MenuTrigger>
      <MenuContent
        align="start"
        className="w-[var(--radix-dropdown-menu-trigger-width)] min-w-64"
      >
        <div className="relative px-1 pt-0.5 pb-1">
          <Search aria-hidden size={13} className="pointer-events-none absolute top-1/2 left-3 -translate-y-[55%] text-fg-muted" />
          <input
            ref={input}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={onSearchKey}
            placeholder="Search servers"
            aria-label="Search servers"
            className={`h-7 w-full rounded-sm border border-border-strong bg-surface pr-2 pl-7 text-body text-fg placeholder:text-fg-faint ${focusRing}`}
          />
        </div>
        <div ref={list} className="max-h-72 overflow-y-auto">
          {servers.length === 0 && <div className="px-2 py-2 text-label text-fg-muted">No servers yet.</div>}
          {servers.length > 0 && shown.length === 0 && <div className="px-2 py-2 text-label text-fg-muted">No match.</div>}
          {shown.map((s) => (
            <MenuItem key={s.id} className="h-auto py-1.5" onSelect={() => onSelect(s.id)}>
              <span className="flex w-full min-w-0 flex-col gap-0.5">
                <span className="flex items-center justify-between gap-2">
                  <span className="truncate font-medium">{s.name}</span>
                  {s.id === selected?.id && <span className="text-label text-fg-muted">Selected</span>}
                </span>
                <span className="truncate font-mono text-label text-fg-muted">{s.host}</span>
                <StateBadge server={s} busy={Boolean(busy[s.id])} />
              </span>
            </MenuItem>
          ))}
        </div>
        <MenuSeparator />
        <MenuItem onSelect={onAdd}>
          <Plus aria-hidden size={14} />
          Add server
        </MenuItem>
      </MenuContent>
    </Menu>
  );
}
