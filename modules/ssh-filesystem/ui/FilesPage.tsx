import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import {
  FILES_LIMITS,
  filesApi,
  type FileDetail,
  type FileEntry,
  type FileListing,
  type FilePreview,
  type FilesInfo,
  type FilesMode,
  type IpcError,
  type UploadSelection,
} from "@ossiframe/client";
import {
  Badge,
  Button,
  Checkbox,
  Code,
  ConfirmDialog,
  DataTable,
  DisconnectedState,
  Dialog,
  EmptyState,
  ErrorState,
  Field,
  IconButton,
  Input,
  KeyValue,
  LoadingState,
  Mono,
  Notice,
  Select,
  Toolbar,
  UnavailableState,
  errorMessage,
  icons,
  type Column,
} from "@ossiframe/ui";
import { humanBytes, modified, octal, permString } from "./format";
import { TransfersSection, useTransfers } from "./Transfers";

const kindIcon = { dir: icons.Folder, file: icons.File, symlink: icons.Link, other: icons.CircleHelp } as const;

function asIpc(e: unknown): IpcError | null {
  return e && typeof e === "object" && "kind" in e ? (e as IpcError) : null;
}

function describe(e: unknown): string {
  const err = asIpc(e);
  if (!err) return "Something went wrong.";
  const msg = errorMessage(err);
  return err.kind === "files" && err.reason === "busy"
    ? `${msg} An Ossiframe operation is running or unresolved on this server. Wait for it to finish or resolve it first.`
    : msg;
}

function isDenied(e: unknown): boolean {
  const err = asIpc(e);
  return err?.kind === "files" && err.reason === "permissionDenied";
}

function sortEntries(entries: FileEntry[]): FileEntry[] {
  return [...entries].sort((a, b) => {
    const da = a.kind === "dir" ? 0 : 1;
    const db = b.kind === "dir" ? 0 : 1;
    return da - db || a.name.localeCompare(b.name);
  });
}

interface Extra {
  path: string | null;
  detail?: FileDetail;
  preview?: FilePreview;
  previewError?: string;
}

type Dlg = "rename" | "move" | "mkdir" | "delete" | "replace";

export function FilesPage({ serverId, connected }: { serverId: string; connected: boolean }) {
  if (!connected) return <DisconnectedState message="Connect to this server to browse its files." />;
  return <Files key={serverId} serverId={serverId} />;
}

function Files({ serverId }: { serverId: string }) {
  const [info, setInfo] = useState<FilesInfo | null>(null);
  const [listing, setListing] = useState<FileListing | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<unknown>(null);
  const [error, setError] = useState<string | null>(null);
  const [pathInput, setPathInput] = useState("");
  const [showHidden, setShowHidden] = useState(false);
  const [search, setSearch] = useState("");
  const [selected, setSelected] = useState<FileEntry | null>(null);
  const [extra, setExtra] = useState<Extra | null>(null);
  const [pending, setPending] = useState(false);
  const [dlg, setDlg] = useState<Dlg | null>(null);
  const [text, setText] = useState("");
  const [upload, setUpload] = useState<UploadSelection | null>(null);
  const dirRef = useRef<string | null>(null);
  const seq = useRef(0);

  const load = useCallback(
    async (path: string) => {
      const n = ++seq.current;
      setLoading(true);
      setLoadError(null);
      try {
        const l = await filesApi.list(serverId, path);
        if (n !== seq.current) return;
        dirRef.current = l.path;
        setListing(l);
        setPathInput(l.path);
        setSelected(null);
      } catch (e) {
        if (n !== seq.current) return;
        setLoadError(e);
      } finally {
        if (n === seq.current) setLoading(false);
      }
    },
    [serverId],
  );

  const refresh = useCallback(() => {
    if (dirRef.current) void load(dirRef.current);
  }, [load]);

  const { transfers, track } = useTransfers(serverId, refresh);

  useEffect(() => {
    let live = true;
    filesApi.info(serverId).then(
      (i) => {
        if (!live) return;
        setInfo(i);
        void load(i.home);
      },
      (e) => {
        if (!live) return;
        setLoadError(e);
        setLoading(false);
      },
    );
    return () => {
      live = false;
    };
  }, [serverId, load]);

  // Details and preview of the selected entry.
  useEffect(() => {
    if (!selected?.path) return;
    let live = true;
    const path = selected.path;
    if (selected.kind === "symlink") {
      filesApi.stat(serverId, path).then((d) => live && setExtra((x) => ({ ...x, path, detail: d })), () => undefined);
    }
    if (selected.kind === "file") {
      filesApi.preview(serverId, path).then(
        (p) => live && setExtra((x) => ({ ...x, path, preview: p })),
        (e) => live && setExtra((x) => ({ ...x, path, previewError: describe(e) })),
      );
    }
    return () => {
      live = false;
    };
  }, [serverId, selected]);

  const ex = extra && extra.path === selected?.path ? extra : null;
  const detail = ex?.detail ?? null;
  const preview = ex?.preview ?? null;
  const previewError = ex?.previewError ?? null;
  const writable = info?.mode === "readWrite" && info.writable;
  const dir = listing?.path ?? null;

  const act = async (fn: () => Promise<unknown>, close = true) => {
    setPending(true);
    setError(null);
    try {
      await fn();
      if (close) setDlg(null);
      refresh();
    } catch (e) {
      setError(describe(e));
      if (close) setDlg(null);
    } finally {
      setPending(false);
    }
  };

  const changeMode = async (mode: FilesMode) => {
    setPending(true);
    setError(null);
    try {
      const m = await filesApi.setMode(serverId, mode);
      setInfo((i) => (i ? { ...i, mode: m } : i));
    } catch (e) {
      setError(describe(e));
    } finally {
      setPending(false);
    }
  };

  const startUpload = async (sel: UploadSelection, overwrite: boolean) => {
    if (!dir) return;
    setPending(true);
    setError(null);
    const t = track();
    try {
      t.attach(await filesApi.upload(serverId, dir, sel.token, overwrite, t.onEvent));
    } catch (e) {
      setError(describe(e));
    } finally {
      setPending(false);
    }
  };

  const pickUpload = async () => {
    setPending(true);
    setError(null);
    try {
      const sel = await filesApi.pickUpload();
      if (!sel) return;
      const exists = listing?.entries.some((e) => e.name === sel.name);
      if (!exists) {
        setPending(false);
        await startUpload(sel, false);
      } else if (!info?.atomicReplace) {
        setError("A file with this name exists, and the server cannot replace files safely. Upload with another name.");
      } else {
        setUpload(sel);
        setDlg("replace");
      }
    } catch (e) {
      setError(describe(e));
    } finally {
      setPending(false);
    }
  };

  const download = async (entry: FileEntry) => {
    if (!entry.path) return;
    setError(null);
    const t = track();
    try {
      const started = await filesApi.download(serverId, entry.path, t.onEvent);
      if (started) t.attach(started);
    } catch (e) {
      setError(describe(e));
    }
  };

  const openDialog = (d: Dlg, initial = "") => {
    setText(initial);
    setDlg(d);
  };

  if (loadError && !listing) {
    if (isDenied(loadError)) {
      return <UnavailableState title="Permission denied" reason={<p>{info ? <>The user <Mono>{info.user}</Mono> cannot read this location.</> : "The SSH user cannot read this location."}</p>} />;
    }
    return <ErrorState title="Cannot list files" message={describe(loadError)} onRetry={() => (info ? void load(info.home) : window.location.reload())} />;
  }
  if (!info || !listing) return <LoadingState label="Opening the file browser…" />;

  const needle = search.trim().toLowerCase();
  const rows = sortEntries(listing.entries).filter(
    (e) => (showHidden || !e.name.startsWith(".")) && (!needle || e.name.toLowerCase().includes(needle)),
  );

  const columns: Column<FileEntry>[] = [
    {
      key: "name",
      header: "Name",
      cell: (e) => {
        const Icon = kindIcon[e.kind];
        return (
          <span className="flex flex-wrap items-center gap-x-2 gap-y-1">
            <Icon aria-hidden size={14} className="shrink-0 text-fg-muted" />
            <span className="break-all">{e.name}</span>
            {e.path === null && <Badge tone="warn">unusable name</Badge>}
          </span>
        );
      },
    },
    { key: "size", header: "Size", align: "right", className: "whitespace-nowrap", cell: (e) => (e.kind === "dir" || e.size === null ? "" : humanBytes(e.size)) },
    { key: "modified", header: "Modified", cell: (e) => modified(e.modified) },
    {
      key: "perm",
      header: "Permissions",
      cell: (e) =>
        e.permissions === null ? "" : (
          <span title={octal(e.permissions)} className="font-mono text-label">
            {permString(e.permissions)}
          </span>
        ),
    },
    { key: "owner", header: "Owner", cell: (e) => (e.uid === null && e.gid === null ? "" : `${e.uid ?? "?"}:${e.gid ?? "?"}`) },
    {
      key: "details",
      header: <span className="sr-only">Details</span>,
      cell: (e) =>
        e.path !== null && (
          <IconButton
            size="sm"
            label={`Details for ${e.name}`}
            icon={<icons.PanelRight size={14} />}
            onClick={(ev) => {
              ev.stopPropagation();
              setSelected(e);
            }}
            onKeyDown={(ev) => ev.stopPropagation()}
          />
        ),
    },
  ];

  const onRow = (e: FileEntry) => {
    if (e.path === null) return;
    if (e.kind === "dir") void load(e.path);
    else setSelected(e);
  };

  const segments = listing.path.split("/").filter(Boolean);
  const crumbs: ReactNode[] = [
    <Button key="/" size="sm" variant="ghost" onClick={() => void load("/")}>
      /
    </Button>,
    ...segments.map((s, i) => {
      const p = `/${segments.slice(0, i + 1).join("/")}`;
      return (
        <Button key={p} size="sm" variant="ghost" onClick={() => void load(p)}>
          {s}
        </Button>
      );
    }),
  ];

  const sel = selected;
  const typedNameOk = dlg === "delete" && sel !== null && text === sel.name;

  return (
    <div className="flex flex-col gap-4">
      <Toolbar aria-label="Files">
        <nav aria-label="Path" className="flex flex-wrap items-center">
          {crumbs}
        </nav>
        <form
          className="flex min-w-60 flex-1 items-center gap-1"
          onSubmit={(e) => {
            e.preventDefault();
            if (pathInput.trim()) void load(pathInput.trim());
          }}
        >
          <Input aria-label="Go to path" value={pathInput} onChange={(e) => setPathInput(e.target.value)} spellCheck={false} />
        </form>
        <Button variant="secondary" disabled={!listing.parent} onClick={() => listing.parent && void load(listing.parent)}>
          <icons.ArrowUp size={14} aria-hidden /> Up
        </Button>
        <Button variant="secondary" onClick={refresh} disabled={loading}>
          <icons.RefreshCw size={14} aria-hidden /> Refresh
        </Button>
      </Toolbar>
      <Toolbar aria-label="Filters and mode">
        <Checkbox label="Show hidden files" checked={showHidden} onChange={(e) => setShowHidden(e.target.checked)} />
        <Input
          aria-label="Search by name"
          placeholder="Search by name"
          className="w-48"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
        />
        <span className="ml-auto flex items-center gap-2">
          {!info.writable && <span className="text-label text-fg-muted">This app was built without file changes.</span>}
          <span className="w-40">
            <Select aria-label="Mode" value={info.mode} disabled={pending || !info.writable} onChange={(e) => void changeMode(e.target.value as FilesMode)}>
              <option value="readOnly">Read-only</option>
              {info.writable && <option value="readWrite">Read and write</option>}
            </Select>
          </span>
        </span>
        {writable && (
          <>
            <Button variant="secondary" disabled={pending} onClick={() => openDialog("mkdir")}>
              <icons.FolderPlus size={14} aria-hidden /> New folder
            </Button>
            <Button variant="secondary" disabled={pending} onClick={() => void pickUpload()}>
              <icons.Upload size={14} aria-hidden /> Upload
            </Button>
          </>
        )}
      </Toolbar>

      {writable && <Notice tone="warn">Changes apply directly as {info.user}. Ossiframe does not track or undo them.</Notice>}
      {error && <Notice tone="error">{error}</Notice>}
      {loadError !== null && <Notice tone="error">{isDenied(loadError) ? `The user ${info.user} cannot read that location.` : describe(loadError)}</Notice>}
      {listing.truncated && <Notice tone="info">Only the first {FILES_LIMITS.maxEntries.toLocaleString()} entries are shown.</Notice>}

      <div className={sel ? "grid gap-4 lg:grid-cols-[minmax(0,1fr)_320px]" : ""}>
        <div className="min-w-0">
          {loading ? (
            <LoadingState label="Loading directory…" />
          ) : listing.entries.length === 0 ? (
            <EmptyState title="This directory is empty" />
          ) : (
            <DataTable
              label={`Files in ${listing.path}`}
              columns={columns}
              rows={rows}
              rowKey={(e) => e.name}
              selectedKey={sel?.name ?? null}
              onRowClick={onRow}
              empty="No entries match."
            />
          )}
        </div>
        {sel && (
          <aside aria-label="Selected entry" className="flex min-w-0 flex-col gap-3 rounded-md border border-border p-3">
            <div className="flex items-start justify-between gap-2">
              <h2 className="text-section font-semibold break-all">{sel.name}</h2>
              <IconButton size="sm" label="Close details" icon={<icons.X size={14} />} onClick={() => setSelected(null)} />
            </div>
            <KeyValue
              rows={[
                ["Type", sel.kind],
                ["Path", sel.path ? <Mono key="p">{sel.path}</Mono> : "unusable name"],
                ["Size", sel.size === null ? "" : humanBytes(sel.size)],
                ["Modified", modified(sel.modified)],
                ["Permissions", sel.permissions === null ? "" : `${permString(sel.permissions)} (${octal(sel.permissions)})`],
                ["Owner", `${sel.uid ?? "?"}:${sel.gid ?? "?"}`],
                ...(sel.kind === "symlink" ? ([["Link target", detail?.linkTarget ? <Mono key="t">{detail.linkTarget}</Mono> : "unknown"]] as [string, ReactNode][]) : []),
              ]}
            />
            {sel.kind === "file" && (
              <div className="flex flex-col gap-1">
                {previewError && <Notice tone="error">{previewError}</Notice>}
                {!preview && !previewError && <LoadingState label="Loading preview…" rows={2} />}
                {preview?.binary && <p className="text-body text-fg-muted">Binary file. Download it instead.</p>}
                {preview && !preview.binary && (
                  <>
                    <Code maxHeight={280}>{preview.text ?? ""}</Code>
                    {preview.truncated && (
                      <p className="text-label text-fg-muted">
                        First {humanBytes(FILES_LIMITS.previewBytes)} of {preview.size === null ? "the file" : humanBytes(preview.size)}
                      </p>
                    )}
                  </>
                )}
              </div>
            )}
            {sel.path && (
              <div className="flex flex-wrap gap-2">
                {sel.kind === "file" && (
                  <Button variant="secondary" onClick={() => void download(sel)}>
                    <icons.Download size={14} aria-hidden /> Download
                  </Button>
                )}
                {writable && (
                  <>
                    <Button variant="secondary" disabled={pending} onClick={() => openDialog("rename", sel.name)}>
                      Rename
                    </Button>
                    <Button variant="secondary" disabled={pending} onClick={() => openDialog("move", listing.path)}>
                      Move
                    </Button>
                    <Button variant="danger" disabled={pending} onClick={() => openDialog("delete")}>
                      Delete
                    </Button>
                  </>
                )}
              </div>
            )}
          </aside>
        )}
      </div>

      <TransfersSection transfers={transfers} onError={(e) => setError(describe(e))} />

      <NameDialog
        open={dlg === "mkdir"}
        title="New folder"
        label="Folder name"
        confirm="Create"
        value={text}
        onValue={setText}
        busy={pending}
        onClose={() => setDlg(null)}
        onSubmit={() => dir && act(() => filesApi.mkdir(serverId, dir, text.trim()))}
      />
      <NameDialog
        open={dlg === "rename"}
        title="Rename"
        label="New name"
        confirm="Rename"
        value={text}
        onValue={setText}
        busy={pending}
        onClose={() => setDlg(null)}
        onSubmit={() => sel?.path && dir && act(() => filesApi.rename(serverId, sel.path!, dir, text.trim()))}
      />
      <NameDialog
        open={dlg === "move"}
        title="Move"
        label="Destination directory (absolute path)"
        confirm="Move"
        value={text}
        onValue={setText}
        busy={pending}
        onClose={() => setDlg(null)}
        onSubmit={() => sel?.path && act(() => filesApi.rename(serverId, sel.path!, text.trim(), sel.name))}
      />
      <ConfirmDialog
        open={dlg === "delete"}
        onOpenChange={(o) => !o && setDlg(null)}
        title={`Delete ${sel?.name ?? ""}`}
        description="This deletes files, symbolic links (only the link) and empty directories. Directories that are not empty are refused. It cannot be undone."
        confirmLabel="Delete"
        destructive
        busy={pending || !typedNameOk}
        onConfirm={() => sel?.path && act(() => filesApi.remove(serverId, sel.path!, text).then(() => setSelected(null)))}
      >
        <Field label={`Type ${sel?.name ?? "the name"} to confirm`}>
          {(p) => <Input {...p} value={text} onChange={(e) => setText(e.target.value)} autoComplete="off" spellCheck={false} />}
        </Field>
      </ConfirmDialog>
      <ConfirmDialog
        open={dlg === "replace"}
        onOpenChange={(o) => !o && setDlg(null)}
        title="Replace existing file?"
        description={`${upload?.name ?? "A file"} already exists in this directory. The upload replaces it atomically. The old content is not kept.`}
        confirmLabel="Replace"
        destructive
        busy={pending}
        onConfirm={() => {
          setDlg(null);
          if (upload) void startUpload(upload, true);
        }}
      />
    </div>
  );
}

function NameDialog({
  open,
  title,
  label,
  confirm,
  value,
  onValue,
  busy,
  onClose,
  onSubmit,
}: {
  open: boolean;
  title: string;
  label: string;
  confirm: string;
  value: string;
  onValue: (v: string) => void;
  busy: boolean;
  onClose: () => void;
  onSubmit: () => void;
}) {
  const ready = value.trim().length > 0 && !busy;
  return (
    <Dialog
      open={open}
      onOpenChange={(o) => !o && onClose()}
      title={title}
      footer={
        <>
          <Button variant="secondary" onClick={onClose}>
            Cancel
          </Button>
          <Button disabled={!ready} onClick={onSubmit}>
            {confirm}
          </Button>
        </>
      }
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (ready) onSubmit();
        }}
      >
        <Field label={label}>{(p) => <Input {...p} value={value} onChange={(e) => onValue(e.target.value)} autoComplete="off" spellCheck={false} />}</Field>
      </form>
    </Dialog>
  );
}
