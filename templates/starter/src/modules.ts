import type { ModuleUi } from "@ossiframe/ui";
// Generator insertion point: one `import * as <alias> from "./modules/<id>";` per selected module that has a UI folder.
{{module_ui_imports}}

/** What a module UI folder may export: `moduleUi` (one page) or `moduleUis` (several pages), and optional `hooks`. */
interface PageHooks {
  onStale?: (serverId: string) => void;
  onConnected?: (serverId: string) => void;
  onRemoved?: (serverId: string) => void;
}
interface ModuleUiExports {
  moduleUi?: ModuleUi;
  moduleUis?: ModuleUi[];
  /** Page ids of other modules that this module's pages replace (for example the audit Overview). */
  replaces?: string[];
  hooks?: PageHooks;
}

// Generator insertion point: one `<alias>,` per imported module UI, in module order.
const entries: ModuleUiExports[] = [
  {{module_ui_list}}
];

const replaced = new Set(entries.flatMap((e) => e.replaces ?? []));
/** Module pages shown in the sidebar. With no modules the app shows connection info only. Duplicate ids are refused by the shell. */
export const pages: ModuleUi[] = entries.flatMap((e) => {
  const own = e.moduleUis ?? (e.moduleUi ? [e.moduleUi] : []);
  // A replaced page is dropped only where another module declares the replacement; that module keeps the id.
  return e.replaces ? own : own.filter((p) => !replaced.has(p.id));
});

export const onStale = (id: string) => entries.forEach((e) => e.hooks?.onStale?.(id));
export const onConnected = (id: string) => entries.forEach((e) => e.hooks?.onConnected?.(id));
export const onRemoved = (id: string) => entries.forEach((e) => e.hooks?.onRemoved?.(id));
