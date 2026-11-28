import { useId } from "react";
import { cn } from "./cn";

export interface MetricSeries {
  label: string;
  /** One value per sample. `null` is a gap: the line is broken there. */
  points: (number | null)[];
}
export interface MetricChartProps {
  /** Accessible name, also shown as the chart heading. */
  title: string;
  series: MetricSeries[];
  /** Formats y-axis labels, e.g. percent or bytes per second. */
  format: (value: number) => string;
  /** Fixed top of the y-axis. Default: the largest value, at least 1. */
  max?: number;
  className?: string;
}

const W = 600;
const H = 140;
const LEFT = 64;
const TOP = 8;
const BOTTOM = 8;
// Literal class names so Tailwind can see them.
const STROKES = ["stroke-sky-500", "stroke-amber-500", "stroke-emerald-500", "stroke-fuchsia-500"];
const FILLS = ["fill-sky-500", "fill-amber-500", "fill-emerald-500", "fill-fuchsia-500"];
const SWATCHES = ["bg-sky-500", "bg-amber-500", "bg-emerald-500", "bg-fuchsia-500"];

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

/** Plain SVG line chart with gaps for null points. No animation, no dependencies. */
export function MetricChart({ title, series, format, max, className }: MetricChartProps) {
  const titleId = useId();
  const n = Math.max(1, ...series.map((s) => s.points.length));
  let top = max ?? 0;
  if (max === undefined) {
    for (const s of series) for (const v of s.points) if (v !== null && Number.isFinite(v) && v > top) top = v;
  }
  if (!(top > 0)) top = 1;
  const plotW = W - LEFT - 4;
  const plotH = H - TOP - BOTTOM;
  const x = (i: number) => LEFT + (n <= 1 ? plotW : (i / (n - 1)) * plotW);
  const y = (v: number) => TOP + plotH - (Math.min(v, top) / top) * plotH;
  const ticks = [0, 0.5, 1];
  return (
    <figure className={cn("flex flex-col gap-1", className)}>
      <figcaption className="text-xs font-medium text-slate-600 dark:text-slate-300">{title}</figcaption>
      <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-labelledby={titleId} className="h-36 w-full">
        <title id={titleId}>{title}</title>
        {ticks.map((t) => (
          <g key={t}>
            <line
              x1={LEFT}
              x2={W - 4}
              y1={y(top * t)}
              y2={y(top * t)}
              className="stroke-slate-200 dark:stroke-slate-800"
              strokeWidth={1}
            />
            <text x={LEFT - 6} y={y(top * t) + 4} textAnchor="end" className="fill-slate-500 text-[11px]">
              {format(top * t)}
            </text>
          </g>
        ))}
        {series.map((s, si) => {
          const segs = segments(s.points);
          return (
            <g key={s.label}>
              {segs.map((seg, k) =>
                seg.length === 1 ? (
                  <circle key={k} cx={x(seg[0]![0])} cy={y(seg[0]![1])} r={2} className={cn(FILLS[si % FILLS.length])} />
                ) : (
                  <g key={k}>
                    <path
                      d={`${seg.map(([i, v], j) => `${j === 0 ? "M" : "L"}${x(i).toFixed(1)} ${y(v).toFixed(1)}`).join(" ")} L${x(seg[seg.length - 1]![0]).toFixed(1)} ${y(0)} L${x(seg[0]![0]).toFixed(1)} ${y(0)} Z`}
                      className={cn(FILLS[si % FILLS.length], "stroke-none opacity-10")}
                    />
                    <path
                      d={seg.map(([i, v], j) => `${j === 0 ? "M" : "L"}${x(i).toFixed(1)} ${y(v).toFixed(1)}`).join(" ")}
                      fill="none"
                      strokeWidth={1.5}
                      strokeLinejoin="round"
                      className={STROKES[si % STROKES.length]}
                    />
                  </g>
                ),
              )}
            </g>
          );
        })}
      </svg>
      {series.length > 1 && (
        <ul className="flex flex-wrap gap-x-4 text-xs text-slate-600 dark:text-slate-400">
          {series.map((s, si) => (
            <li key={s.label} className="flex items-center gap-1.5">
              <span aria-hidden className={cn("size-2 rounded-sm", SWATCHES[si % SWATCHES.length])} />
              {s.label}
            </li>
          ))}
        </ul>
      )}
    </figure>
  );
}
