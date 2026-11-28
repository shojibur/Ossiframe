import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { cn } from "./cn";
import { readStored, writeStored } from "./storage";

export interface ResizableOptions {
  /** localStorage key for the width in px. */
  storageKey: string;
  min: number;
  max: number;
  default: number;
  /** The edge of the panel that carries the handle. A handle on the right edge grows the panel when dragged right. */
  side: "left" | "right";
}

export interface Resizable {
  width: number;
  min: number;
  max: number;
  side: "left" | "right";
  dragging: boolean;
  setWidth: (w: number) => void;
  reset: () => void;
  bind: {
    onPointerDown: (e: PointerEvent) => void;
    onPointerMove: (e: PointerEvent) => void;
    onPointerUp: (e: PointerEvent) => void;
    onPointerCancel: (e: PointerEvent) => void;
    onKeyDown: (e: KeyboardEvent) => void;
  };
}

const STEP = 16;
const isNumber = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v);

/** Width state for a resizable panel. Pointer drag and arrow keys; saved locally. */
export function useResizable({ storageKey, min, max, default: initial, side }: ResizableOptions): Resizable {
  const clamp = useCallback((w: number) => Math.min(max, Math.max(min, Math.round(w))), [min, max]);
  const [width, setWidthState] = useState(() => clamp(readStored(storageKey, initial, isNumber)));
  const [dragging, setDragging] = useState(false);
  const drag = useRef<{ x: number; w: number } | null>(null);

  const setWidth = useCallback(
    (w: number) => {
      const v = clamp(w);
      setWidthState(v);
      writeStored(storageKey, v);
    },
    [clamp, storageKey],
  );

  // While dragging, show the resize cursor everywhere and stop text selection.
  useEffect(() => {
    if (!dragging) return;
    const prevCursor = document.body.style.cursor;
    const prevSelect = document.body.style.userSelect;
    document.body.style.cursor = "col-resize";
    document.body.style.userSelect = "none";
    return () => {
      document.body.style.cursor = prevCursor;
      document.body.style.userSelect = prevSelect;
    };
  }, [dragging]);

  const sign = side === "right" ? 1 : -1;

  const bind: Resizable["bind"] = {
    onPointerDown: (e) => {
      if (e.button !== 0) return;
      e.currentTarget.setPointerCapture(e.pointerId);
      drag.current = { x: e.clientX, w: width };
      setDragging(true);
    },
    onPointerMove: (e) => {
      if (!drag.current) return;
      setWidthState(clamp(drag.current.w + sign * (e.clientX - drag.current.x)));
    },
    onPointerUp: (e) => {
      if (!drag.current) return;
      const w = clamp(drag.current.w + sign * (e.clientX - drag.current.x));
      drag.current = null;
      setDragging(false);
      setWidth(w);
    },
    onPointerCancel: () => {
      drag.current = null;
      setDragging(false);
    },
    onKeyDown: (e) => {
      // ArrowRight grows a panel whose handle is on its right edge; ArrowLeft grows one with the handle on its left edge.
      if (e.key === "ArrowRight") setWidth(width + sign * STEP);
      else if (e.key === "ArrowLeft") setWidth(width - sign * STEP);
      else if (e.key === "Home") setWidth(min);
      else if (e.key === "End") setWidth(max);
      else return;
      e.preventDefault();
    },
  };

  return { width, min, max, side, dragging, setWidth, reset: () => setWidth(initial), bind };
}

/** Drag handle on a panel edge. The parent must be `position: relative`. */
export function ResizeHandle({ resizable, label }: { resizable: Resizable; label: string }) {
  const { width, min, max, side, dragging, bind, reset } = resizable;
  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      aria-valuenow={width}
      aria-valuemin={min}
      aria-valuemax={max}
      tabIndex={0}
      onDoubleClick={reset}
      {...bind}
      className={cn(
        "absolute inset-y-0 z-10 w-1.5 cursor-col-resize touch-none transition-colors hover:bg-accent/40 focus-visible:bg-accent/60 focus-visible:outline-none",
        side === "right" ? "-right-[3px]" : "-left-[3px]",
        dragging && "bg-accent/60",
      )}
    />
  );
}
