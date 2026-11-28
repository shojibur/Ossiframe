import type { KeyboardEvent, ReactNode } from "react";
import { cn } from "./cn";
import { focusRing } from "./styles";

export interface Column<T> {
  key: string;
  header: ReactNode;
  cell: (row: T) => ReactNode;
  /** Right-align numbers. */
  align?: "left" | "right";
  className?: string;
}

/** Dense table: 32 px rows, a header row, an empty row, and optional keyboard-reachable row click. */
export function DataTable<T>({
  columns,
  rows,
  rowKey,
  empty = "Nothing to show.",
  onRowClick,
  selectedKey,
  label,
}: {
  columns: Column<T>[];
  rows: T[];
  rowKey: (row: T) => string;
  empty?: ReactNode;
  onRowClick?: (row: T) => void;
  /** Key of the selected row, highlighted and marked `aria-selected`. */
  selectedKey?: string | null;
  /** Accessible name of the table. */
  label?: string;
}) {
  const onKey = (e: KeyboardEvent, row: T) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      onRowClick?.(row);
    }
  };
  return (
    <div className="overflow-x-auto rounded-md border border-border">
      <table aria-label={label} className="w-full border-collapse text-body">
        <thead>
          <tr className="h-8 border-b border-border bg-sidebar text-label text-fg-muted">
            {columns.map((c) => (
              <th key={c.key} scope="col" className={cn("px-3 font-medium", c.align === "right" ? "text-right" : "text-left", c.className)}>
                {c.header}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.length === 0 && (
            <tr className="h-8">
              <td colSpan={columns.length} className="px-3 text-fg-muted">
                {empty}
              </td>
            </tr>
          )}
          {rows.map((row) => {
            const selected = selectedKey != null && rowKey(row) === selectedKey;
            return (
            <tr
              key={rowKey(row)}
              aria-selected={selectedKey !== undefined ? selected : undefined}
              tabIndex={onRowClick ? 0 : undefined}
              onClick={onRowClick ? () => onRowClick(row) : undefined}
              onKeyDown={onRowClick ? (e) => onKey(e, row) : undefined}
              className={cn(
                "h-8 border-b border-border last:border-b-0",
                onRowClick && `cursor-pointer hover:bg-hover ${focusRing} focus-visible:-outline-offset-2`,
                selected && "bg-hover",
              )}
            >
              {columns.map((c) => (
                <td key={c.key} className={cn("px-3", c.align === "right" && "text-right tabular-nums", c.className)}>
                  {c.cell(row)}
                </td>
              ))}
            </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
