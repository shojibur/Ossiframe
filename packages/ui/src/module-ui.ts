import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";

/** An optional module page shown in the shell. `id` equals the Rust module id (or `<id>/<page>` for several pages). */
export interface ModuleUi {
  id: string;
  title: string;
  Page: (props: { serverId: string; connected: boolean }) => ReactNode;
  /** Sidebar group heading. Pages without one are listed at the top level. */
  group?: string;
  /** Pages with the same `section` become one sidebar entry titled by the section, and their pages become tabs. */
  section?: string;
  icon?: LucideIcon;
  /** The page works without a connection (it shows saved data), so it renders while disconnected. */
  offline?: boolean;
}

export interface NavEntry {
  key: string;
  title: string;
  icon?: LucideIcon;
  pages: ModuleUi[];
}

export interface NavBlock {
  /** `null` for pages without a group. */
  group: string | null;
  entries: NavEntry[];
}

/**
 * Turns the flat page list into sidebar blocks. Order follows `pages`: an entry or a group is placed
 * where it first occurs. Ungrouped entries that follow each other share one block with no heading.
 */
export function buildNav(pages: ModuleUi[]): NavBlock[] {
  // Two pages with one id would share selection and links: a composition error, never resolved silently.
  const ids = new Set<string>();
  for (const p of pages) {
    if (ids.has(p.id)) throw new Error(`Duplicate module page id "${p.id}". Each composed page needs its own id.`);
    ids.add(p.id);
  }
  const entries = new Map<string, { entry: NavEntry; group: string | null }>();
  const order: string[] = [];
  for (const p of pages) {
    const key = p.section ? `section:${p.section}` : `page:${p.id}`;
    const existing = entries.get(key);
    if (existing) {
      existing.entry.pages.push(p);
      if (!existing.entry.icon && p.icon) existing.entry.icon = p.icon;
      continue;
    }
    const entry: NavEntry = { key, title: p.section ?? p.title, pages: [p], ...(p.icon ? { icon: p.icon } : {}) };
    entries.set(key, { entry, group: p.group ?? null });
    order.push(key);
  }
  const blocks: NavBlock[] = [];
  for (const key of order) {
    const { entry, group } = entries.get(key)!;
    const last = blocks[blocks.length - 1];
    if (group === null) {
      if (last && last.group === null) last.entries.push(entry);
      else blocks.push({ group: null, entries: [entry] });
    } else {
      const block = blocks.find((b) => b.group === group);
      if (block) block.entries.push(entry);
      else blocks.push({ group, entries: [entry] });
    }
  }
  return blocks;
}
