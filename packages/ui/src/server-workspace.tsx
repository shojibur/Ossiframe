import {
  Monitor,
  Moon,
  MoreHorizontal,
  PanelLeft,
  Search,
  Sun,
} from "lucide-react";
import { useCallback, useMemo, useState, type ReactNode } from "react";
import { useServerConnections, type Server } from "@ossiframe/client";
import { Kbd, Shortcut, modKey } from "./badge";
import { Button, IconButton } from "./button";
import {
  ConfirmRemoveDialog,
  CredentialDialog,
  HostKeyChangedDialog,
  HostKeyDialog,
} from "./dialogs";
import { errorMessage } from "./format";
import { PageHeader } from "./layout";
import {
  Menu,
  MenuContent,
  MenuItem,
  MenuLabel,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
  MenuTrigger,
} from "./menu";
import { buildNav, type ModuleUi, type NavEntry } from "./module-ui";
import {
  QuickSwitcher,
  serverQuickItems,
  type QuickItem,
} from "./quick-switcher";
import { ResizeHandle, useResizable } from "./resizable";
import { ServerForm } from "./server-form";
import { ServerMenu } from "./server-menu";
import { SidebarNav } from "./sidebar-nav";
import { useModShortcut } from "./shortcuts";
import { StateBadge } from "./state-badge";
import { DisconnectedState, EmptyState } from "./states";
import { Notice } from "./status";
import { isBoolean, isRecord, isStringOrNull, useStored } from "./storage";
import { focusRing } from "./styles";
import { WorkspaceNavContext, type WorkspaceNav } from "./workspace-nav";
import { Tabs, tabId, tabPanelId, type TabItem } from "./tabs";
import { useTheme, type ThemePreference } from "./theme";

export type { ModuleUi } from "./module-ui";

export interface ServerWorkspaceProps {
  /** Application name shown above the server selector. */
  title: string;
  /** Module pages shown in the sidebar. Pages with the same `section` share one entry and appear as tabs. */
  pages?: ModuleUi[];
  /**
   * Text shown in the main area when no server exists yet (first-time experience). Replaces the
   * default explanation (host, SSH user, key or password, host key check). The "Add server"
   * action is always shown below it.
   */
  welcome?: ReactNode;
  /** Extra content rendered below the active page. */
  children?: (ctx: { server: Server; connected: boolean }) => ReactNode;
  /** Data the app loaded for a server is out of date (disconnected, lost, edited). */
  onStale?: (serverId: string) => void;
  /** A connect attempt succeeded and the server list was refreshed. */
  onConnected?: (serverId: string) => void;
  /** A server profile was removed. */
  onRemoved?: (serverId: string) => void;
}

const isStringRecord = isRecord((x): x is string => typeof x === "string");
const isBoolRecord = isRecord(isBoolean);

const themeLabels: Record<ThemePreference, string> = {
  system: "System",
  light: "Light",
  dark: "Dark",
};
const themeIcons = { system: Monitor, light: Sun, dark: Moon };

/**
 * App shell: sidebar with the server selector and page navigation, a page header with the
 * connection state, and every connection dialog. Works without any module page: it then
 * shows only profile, endpoint, state and the pinned host key fingerprint.
 */
export function ServerWorkspace({
  title,
  pages = [],
  welcome,
  children,
  onStale,
  onConnected,
  onRemoved,
}: ServerWorkspaceProps) {
  const [selected, setSelected] = useStored<string | null>(
    "ossiframe.server.selected",
    null,
    isStringOrNull,
  );
  const [pageByServer, setPageByServer] = useStored<Record<string, string>>(
    "ossiframe.page.selected",
    {},
    isStringRecord,
  );
  const [collapsed, setCollapsed] = useStored<boolean>(
    "ossiframe.sidebar.collapsed",
    false,
    isBoolean,
  );
  const [collapsedGroups, setCollapsedGroups] = useStored<
    Record<string, boolean>
  >("ossiframe.nav.groups", {}, isBoolRecord);
  const [switcher, setSwitcher] = useState(false);
  const sidebar = useResizable({
    storageKey: "ossiframe.sidebar.width",
    min: 196,
    max: 360,
    default: 232,
    side: "right",
  });
  const theme = useTheme();

  const c = useServerConnections({
    formatError: errorMessage,
    onStale,
    onConnected,
    onRemoved: (id) => {
      setSelected((s) => (s === id ? null : s));
      onRemoved?.(id);
    },
  });
  const { servers, dialog } = c;
  const server = servers.find((s) => s.id === selected) ?? servers[0] ?? null;
  const dialogServer =
    "serverId" in dialog
      ? servers.find((s) => s.id === dialog.serverId)
      : undefined;
  const connected = server?.state === "connected";
  const connecting = server
    ? Boolean(c.busy[server.id]) || server.state === "connecting"
    : false;

  const blocks = useMemo(() => buildNav(pages), [pages]);
  const activePage =
    (server && pages.find((p) => p.id === pageByServer[server.id])) ?? pages[0];
  const activeEntry = activePage
    ? blocks.flatMap((b) => b.entries).find((e) => e.pages.includes(activePage))
    : undefined;

  const setPage = useCallback(
    (serverId: string, pageId: string) =>
      setPageByServer((m) => ({ ...m, [serverId]: pageId })),
    [setPageByServer],
  );
  const selectEntry = (entry: NavEntry) => {
    if (!server) return;
    const remembered = entry.pages.find(
      (p) => p.id === pageByServer[server.id],
    );
    setPage(server.id, (remembered ?? entry.pages[0])!.id);
  };

  const serverId = server?.id ?? null;
  const nav = useMemo<WorkspaceNav>(
    () => ({
      canGoTo: (pageId) =>
        serverId !== null && pages.some((p) => p.id === pageId),
      goTo: (pageId) => {
        if (serverId !== null && pages.some((p) => p.id === pageId))
          setPage(serverId, pageId);
      },
    }),
    [serverId, pages, setPage],
  );
  const toggleSidebar = useCallback(
    () => setCollapsed((v) => !v),
    [setCollapsed],
  );
  const openSwitcher = useCallback(() => setSwitcher(true), []);
  useModShortcut("\\", toggleSidebar);
  useModShortcut("k", openSwitcher);

  const quickItems = useMemo<QuickItem[]>(() => {
    const items = serverQuickItems(servers, setSelected);
    if (server) {
      for (const p of pages) {
        items.push({
          id: `page:${p.id}`,
          kind: "Page",
          label: p.section ? `${p.section} · ${p.title}` : p.title,
          ...(p.group ? { detail: p.group } : {}),
          run: () => setPage(server.id, p.id),
        });
      }
    }
    return items;
  }, [servers, server, pages, setSelected, setPage]);

  const endpoint = server
    ? `${server.username}@${server.host}:${server.port}`
    : "";
  const hostKey = server?.pinnedHostKey
    ? `${server.pinnedHostKey.keyType} ${server.pinnedHostKey.sha256}`
    : null;
  const tabs: TabItem[] | null =
    activeEntry && activeEntry.pages.length > 1
      ? activeEntry.pages.map((p) => ({ id: p.id, label: p.title }))
      : null;
  const showPage =
    Boolean(activePage) && (connected || activePage?.offline === true);

  const ThemeIcon = themeIcons[theme.preference];

  const toggle = (
    <IconButton
      label={`${collapsed ? "Show" : "Hide"} sidebar (${modKey}\\)`}
      icon={<PanelLeft size={16} />}
      aria-expanded={!collapsed}
      onClick={toggleSidebar}
    />
  );

  return (
    <WorkspaceNavContext.Provider value={nav}>
      <div className="flex h-screen bg-surface text-fg">
        {!collapsed && (
          <aside
            aria-label="Sidebar"
            style={{ width: sidebar.width }}
            className="relative flex shrink-0 flex-col border-r border-border bg-sidebar"
          >
            <div className="flex flex-col gap-2 px-3 pt-3 pb-2">
              <span className="px-1 text-section font-semibold">{title}</span>
              <ServerMenu
                servers={servers}
                selected={server}
                busy={c.busy}
                onSelect={setSelected}
                onAdd={() => c.openForm(null)}
              />
              <button
                type="button"
                onClick={openSwitcher}
                className={`flex h-7 w-full items-center gap-2 rounded-md px-2 text-body text-fg-muted hover:bg-hover hover:text-fg ${focusRing}`}
              >
                <Search aria-hidden size={14} />
                <span className="flex-1 text-left">Go to…</span>
                <Shortcut keys="K" />
              </button>
            </div>
            {server ? (
              <SidebarNav
                blocks={blocks}
                activeKey={activeEntry?.key ?? null}
                collapsedGroups={collapsedGroups}
                onToggleGroup={(g) =>
                  setCollapsedGroups((m) => ({ ...m, [g]: !m[g] }))
                }
                onSelect={selectEntry}
              />
            ) : (
              <div className="flex-1" />
            )}
            <div className="border-t border-border p-2">
              <Menu>
                <MenuTrigger
                  className={`flex h-7 w-full items-center gap-2 rounded-md px-2 text-body text-fg-muted hover:bg-hover hover:text-fg ${focusRing}`}
                >
                  <ThemeIcon aria-hidden size={15} />
                  Theme: {themeLabels[theme.preference]}
                </MenuTrigger>
                <MenuContent side="top" align="start">
                  <MenuLabel>Theme</MenuLabel>
                  <MenuRadioGroup
                    value={theme.preference}
                    onValueChange={(v) =>
                      theme.setPreference(v as ThemePreference)
                    }
                  >
                    <MenuRadioItem value="system">System</MenuRadioItem>
                    <MenuRadioItem value="light">Light</MenuRadioItem>
                    <MenuRadioItem value="dark">Dark</MenuRadioItem>
                  </MenuRadioGroup>
                </MenuContent>
              </Menu>
            </div>
            <ResizeHandle resizable={sidebar} label="Resize sidebar" />
          </aside>
        )}
        <main className="flex min-w-0 flex-1 flex-col">
          {server ? (
            <PageHeader
              leading={toggle}
              title={server.name}
              status={<StateBadge server={server} busy={connecting} />}
              description={
                <span className="flex flex-wrap items-baseline gap-x-3 gap-y-0.5">
                  <span className="font-mono text-label">{endpoint}</span>
                  <span className="text-label">
                    Host key:{" "}
                    {hostKey ? (
                      <span className="font-mono [overflow-wrap:anywhere]">{hostKey}</span>
                    ) : (
                      "none pinned yet (verified on first connection)"
                    )}
                  </span>
                </span>
              }
              actions={
                <>
                  {connected ? (
                    <Button
                      variant="secondary"
                      onClick={() => void c.disconnect(server.id)}
                    >
                      Disconnect
                    </Button>
                  ) : (
                    // The disconnected card below has its own Connect button.
                    showPage && (
                      <Button
                        onClick={() => void c.connect(server.id)}
                        disabled={connecting}
                      >
                        Connect
                      </Button>
                    )
                  )}
                  <Menu>
                    <MenuTrigger asChild>
                      <IconButton
                        label="Server actions"
                        icon={<MoreHorizontal size={16} />}
                      />
                    </MenuTrigger>
                    <MenuContent align="end">
                      <MenuItem onSelect={() => c.openForm(server)}>
                        Edit server
                      </MenuItem>
                      <MenuItem onSelect={() => c.openRemove(server.id)}>
                        Remove server
                      </MenuItem>
                      <MenuSeparator />
                      <MenuItem
                        onSelect={openSwitcher}
                        shortcut={<Shortcut keys="K" />}
                      >
                        Go to…
                      </MenuItem>
                      <MenuItem
                        onSelect={toggleSidebar}
                        shortcut={
                          <span className="inline-flex gap-0.5">
                            <Kbd>{modKey}</Kbd>
                            <Kbd>\</Kbd>
                          </span>
                        }
                      >
                        {collapsed ? "Show sidebar" : "Hide sidebar"}
                      </MenuItem>
                    </MenuContent>
                  </Menu>
                </>
              }
              tabs={
                tabs && activePage ? (
                  <Tabs
                    tabs={tabs}
                    value={activePage.id}
                    onChange={(id) => setPage(server.id, id)}
                    label={`${activeEntry?.title ?? "Page"} sections`}
                    idPrefix="page"
                  />
                ) : undefined
              }
            />
          ) : (
            <PageHeader
              leading={toggle}
              title={title}
              description={
                servers.length === 0
                  ? "No servers yet."
                  : "Select a server in the sidebar."
              }
            />
          )}
          <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-5">
            {c.globalError && <Notice tone="error">{c.globalError}</Notice>}
            {server ? (
              <>
                {c.errors[server.id] && (
                  <Notice tone="error">{c.errors[server.id]}</Notice>
                )}
                {c.warnings[server.id] && (
                  <Notice tone="warn">{c.warnings[server.id]}</Notice>
                )}
                {showPage && activePage ? (
                  <div
                    role={tabs ? "tabpanel" : undefined}
                    id={tabs ? tabPanelId("page", activePage.id) : undefined}
                    aria-labelledby={
                      tabs ? tabId("page", activePage.id) : undefined
                    }
                    className="flex flex-col gap-5"
                  >
                    <activePage.Page
                      key={`${server.id}:${activePage.id}`}
                      serverId={server.id}
                      connected={connected}
                    />
                  </div>
                ) : (
                  !connected && (
                    <DisconnectedState
                      endpoint={endpoint}
                      hostKey={hostKey}
                      connecting={connecting}
                      onConnect={() => void c.connect(server.id)}
                    />
                  )
                )}
                {connected && pages.length === 0 && (
                  <p className="text-body text-fg-muted">
                    No module pages are installed in this app.
                  </p>
                )}
                {children?.({ server, connected })}
              </>
            ) : (
              <EmptyState
                title="Add your first server"
                description={
                  welcome ?? (
                    <>
                      <p>
                        {title.trim() || "This app"} connects to a server over
                        SSH. You need:
                      </p>
                      <ul className="list-disc pl-5 text-left">
                        <li>
                          The server's host name or IP address, and the SSH
                          user.
                        </li>
                        <li>An SSH key file, or a password.</li>
                      </ul>
                      <p>
                        On the first connection the server's host key
                        fingerprint is shown. You confirm it before anything
                        runs. Nothing is installed on the server.
                      </p>
                    </>
                  )
                }
                action={
                  <Button onClick={() => c.openForm(null)}>Add server</Button>
                }
              />
            )}
          </div>
        </main>
        <QuickSwitcher
          open={switcher}
          onClose={() => setSwitcher(false)}
          items={quickItems}
        />
        {dialog.type === "form" && (
          <ServerForm
            key={dialog.server?.id ?? "new"}
            open
            server={dialog.server}
            onClose={() => c.closeDialog()}
            onSaved={(s) => {
              setSelected(s.id);
              c.profileSaved(s);
            }}
          />
        )}
        {dialog.type === "credential" && dialogServer && (
          <CredentialDialog
            server={dialogServer}
            kind={dialog.kind}
            error={dialog.error}
            onCancel={() => c.closeDialog()}
            onSubmit={(cred, save) =>
              void c.connect(dialog.serverId, cred, save)
            }
          />
        )}
        {dialog.type === "hostKey" && dialogServer && (
          <HostKeyDialog
            server={dialogServer}
            keyType={dialog.keyType}
            sha256={dialog.sha256}
            onCancel={c.closeDialog}
            onTrust={() => void c.trust(dialog.serverId, dialog.token)}
          />
        )}
        {dialog.type === "changed" && dialogServer && (
          <HostKeyChangedDialog
            server={dialogServer}
            pinned={dialog.pinned}
            presented={dialog.presented}
            error={dialog.error}
            onClose={() => c.closeDialog()}
            onReplace={(h) => void c.replace(dialog.serverId, dialog.token, h)}
          />
        )}
        {dialog.type === "remove" && dialogServer && (
          <ConfirmRemoveDialog
            server={dialogServer}
            onCancel={() => c.closeDialog()}
            onConfirm={() => void c.remove(dialog.serverId)}
          />
        )}
      </div>
    </WorkspaceNavContext.Provider>
  );
}
