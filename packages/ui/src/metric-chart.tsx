import { useId, useState, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import { cn } from "./cn";
import { focusRing } from "./styles";

export interface MetricSeries {
  label: string;
  /** One value per sample. `null` is a gap: the line is broken there. */
  points: (number | null)[];
}

export interface MetricChartProps {
  /** Accessible name, also shown as the chart heading. */
  title: string;
  series: MetricSeries[];
  /** Formats the min and max labels and the hover readout, e.g. percent or bytes per second. */
  format: (value: number) => string;
  /** Fixed top of the y-axis. Default: the largest value, at least 1. */
  max?: number;
  /** Time of sample `index` for the hover readout, e.g. a local time string. Optional. */
  timeLabel?: (index: number) => string | null;
  /** Shown in the title row while nothing is hovered, for example the newest value. */
  current?: ReactNode;
  /** Soft fill under the first series. */
  area?: boolean;
  className?: string;
}

// Literal class names so Tailwind can see them.
const STROKES = ["stroke-accent", "stroke-warn", "stroke-ok", "stroke-info"];
const SWATCHES = ["bg-accent", "bg-warn", "bg-ok", "bg-info"];
const DOTS = ["bg-accent", "bg-warn", "bg-ok", "bg-info"];

/** Runs of consecutive non-null points as [index, value] pairs. */
function segments(points: (number | null)[]): [number, number][][] {
  const out: [number, number][][] = [];
  let cur: [number, number][] = [];
  points.forEach((v, i) => {
    if (v === null || !Number.isFinite(v)) {
      if (cur.length) out.push(cur);
      cur = [];
    } else {
      cur.push([i, v]);
    }
  });
  if (cur.length) out.push(cur);
  return out;
}

/**
 * Compact plain SVG line chart with gaps for null points. No dependencies. Fixed height, token
 * colours, a light grid, min and max labels only. Hover (pointer) or focus and arrow keys show a
 * readout of the values and the time of one sample.
 */
export function MetricChart({
  title,
  series,
  format,
  max,
  timeLabel,
  current,
  area,
  className,
}: MetricChartProps) {
  const hintId = useId();
  const [active, setActive] = useState<number | null>(null);
  const n = Math.max(1, ...series.map((s) => s.points.length));
  let top = max ?? 0;
  if (max === undefined) {
    for (const s of series)
      for (const v of s.points)
        if (v !== null && Number.isFinite(v) && v > top) top = v;
  }
  if (!(top > 0)) top = 1;
  const xPct = (i: number) => (n <= 1 ? 100 : (i / (n - 1)) * 100);
  const yPct = (v: number) => 100 - (Math.min(Math.max(v, 0), top) / top) * 100;
  const idx = active === null ? null : Math.min(active, n - 1);

  function onPointerMove(e: PointerEvent<HTMLDivElement>) {
    const r = e.currentTarget.getBoundingClientRect();
    if (r.width <= 0) return;
    const f = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
    setActive(Math.round(f * (n - 1)));
  }
  function onKeyDown(e: KeyboardEvent<HTMLDivElement>) {
    const cur = idx ?? n - 1;
    let next: number;
    if (e.key === "ArrowLeft") next = Math.max(0, cur - 1);
    else if (e.key === "ArrowRight") next = Math.min(n - 1, cur + 1);
    else if (e.key === "Home") next = 0;
    else if (e.key === "End") next = n - 1;
    else if (e.key === "Escape") {
      setActive(null);
      return;
    } else return;
    e.preventDefault();
    setActive(next);
  }

  const readout =
    idx === null
      ? null
      : {
          time: timeLabel?.(idx) ?? `sample ${idx + 1} of ${n}`,
          values: series.map((s) => {
            const v = s.points[idx];
            return {
              label: s.label,
              text:
                v === null || v === undefined || !Number.isFinite(v)
                  ? "—"
                  : format(v),
            };
          }),
        };

  return (
    <figure className={cn("flex min-w-0 flex-col gap-1", className)}>
      <figcaption className="flex h-4 items-baseline justify-between gap-2 text-label text-fg-muted">
        <span className="shrink-0 font-medium">{title}</span>
        <span aria-live="polite" className="truncate tabular-nums text-fg">
          {!readout && current !== undefined && <span className="font-semibold">{current}</span>}
          {readout && (
            <>
              <span className="text-fg-muted">{readout.time}</span>
              {readout.values.map((v) => (
                <span key={v.label}>
                  {" · "}
                  {series.length > 1 && `${v.label} `}
                  {v.text}
                </span>
              ))}
            </>
          )}
        </span>
      </figcaption>
      <div className="flex gap-1.5">
        <div
          aria-hidden
          className="flex w-14 shrink-0 flex-col justify-between text-right text-[11px] leading-none text-fg-muted tabular-nums"
        >
          <span>{format(top)}</span>
          <span>{format(0)}</span>
        </div>
        <div
          role="img"
          tabIndex={0}
          aria-label={title}
          aria-describedby={hintId}
          onPointerMove={onPointerMove}
          onPointerLeave={() => setActive(null)}
          onKeyDown={onKeyDown}
          onFocus={() => setActive((a) => a ?? n - 1)}
          onBlur={() => setActive(null)}
          className={cn(
            "relative h-20 min-w-0 flex-1 touch-none rounded-sm",
            focusRing,
          )}
        >
          <span id={hintId} className="sr-only">
            Use the left and right arrow keys to read values.
          </span>
          <svg
            viewBox="0 0 100 100"
            preserveAspectRatio="none"
            aria-hidden
            className="absolute inset-0 size-full overflow-visible"
          >
            {[0, 50, 100].map((p) => (
              <line
                key={p}
                x1={0}
                x2={100}
                y1={p}
                y2={p}
                className="stroke-border"
                strokeWidth={1}
                vectorEffect="non-scaling-stroke"
              />
            ))}
            {area &&
              series[0] &&
              segments(series[0].points).map((seg, k) =>
                seg.length < 2 ? null : (
                  <path
                    key={`area-${k}`}
                    d={`${seg.map(([i, v], j) => `${j === 0 ? "M" : "L"}${xPct(i).toFixed(2)} ${yPct(v).toFixed(2)}`).join(" ")} L${xPct(seg[seg.length - 1]![0]).toFixed(2)} 100 L${xPct(seg[0]![0]).toFixed(2)} 100 Z`}
                    className="fill-accent/10"
                    stroke="none"
                  />
                ),
              )}
            {series.map((s, si) =>
              segments(s.points).map((seg, k) => {
                const d =
                  seg.length === 1
                    ? `M${xPct(seg[0]![0]).toFixed(2)} ${yPct(seg[0]![1]).toFixed(2)} l0 0`
                    : seg
                        .map(
                          ([i, v], j) =>
                            `${j === 0 ? "M" : "L"}${xPct(i).toFixed(2)} ${yPct(v).toFixed(2)}`,
                        )
                        .join(" ");
                return (
                  <path
                    key={`${s.label}-${k}`}
                    d={d}
                    fill="none"
                    strokeWidth={seg.length === 1 ? 3 : 1.25}
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    vectorEffect="non-scaling-stroke"
                    className={STROKES[si % STROKES.length]}
                  />
                );
              }),
            )}
            {idx !== null && (
              <line
                x1={xPct(idx)}
                x2={xPct(idx)}
                y1={0}
                y2={100}
                className="stroke-border-strong"
                strokeWidth={1}
                vectorEffect="non-scaling-stroke"
              />
            )}
          </svg>
          {idx !== null &&
            series.map((s, si) => {
              const v = s.points[idx];
              if (v === null || v === undefined || !Number.isFinite(v))
                return null;
              return (
                <span
                  key={s.label}
                  aria-hidden
                  style={{ left: `${xPct(idx)}%`, top: `${yPct(v)}%` }}
                  className={cn(
                    "absolute size-1.5 -translate-x-1/2 -translate-y-1/2 rounded-full",
                    DOTS[si % DOTS.length],
                  )}
                />
              );
            })}
        </div>
      </div>
      {series.length > 1 && (
        <ul className="flex flex-wrap gap-x-3 pl-[3.875rem] text-label text-fg-muted">
          {series.map((s, si) => (
            <li key={s.label} className="flex items-center gap-1.5">
              <span
                aria-hidden
                className={cn(
                  "h-0.5 w-3 rounded-sm",
                  SWATCHES[si % SWATCHES.length],
                )}
              />
              {s.label}
            </li>
          ))}
        </ul>
      )}
    </figure>
  );
}
