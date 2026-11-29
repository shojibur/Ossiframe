// Run with: node --test modules/linux-monitoring/tests/health.test.ts
import assert from "node:assert/strict";
import { test } from "node:test";
import { assess } from "../ui/health.ts";
import type { Entry, Filesystem } from "../ui/metrics.ts";

const entry = (p: Partial<Entry> = {}): Entry => ({
  uptime: 100,
  memUsedKb: 400,
  memTotalKb: 1000,
  swapUsedKb: 0,
  swapTotalKb: 0,
  load: [0, 0, 0],
  cpu: 5,
  diskRead: 0,
  diskWrite: 0,
  netRx: 0,
  netTx: 0,
  disks: [],
  interfaces: [],
  ...p,
});
const fs = (mount: string, used: number, avail: number): Filesystem => ({ source: "/dev/x", mount, totalBytes: used + avail, usedBytes: used, availableBytes: avail });

test("a quiet server is ok", () => {
  const a = assess(entry(), [fs("/", 30, 70)]);
  assert.equal(a.level, "ok");
  assert.deepEqual(a.findings, []);
  assert.deepEqual(a.unknown, []);
});

test("no sample yet is unknown", () => {
  assert.equal(assess(undefined, []).level, "unknown");
});

test("thresholds for cpu and memory", () => {
  assert.equal(assess(entry({ cpu: 74 }), [fs("/", 1, 99)]).level, "ok");
  assert.equal(assess(entry({ cpu: 75 }), [fs("/", 1, 99)]).level, "warn");
  assert.equal(assess(entry({ cpu: 90 }), [fs("/", 1, 99)]).level, "critical");
  assert.equal(assess(entry({ memUsedKb: 760 }), [fs("/", 1, 99)]).level, "warn");
  assert.equal(assess(entry({ memUsedKb: 900 }), [fs("/", 1, 99)]).level, "critical");
});

test("disk thresholds name the mount, and critical sorts first", () => {
  const a = assess(entry({ cpu: 80 }), [fs("/", 86, 14), fs("/data", 96, 4)]);
  assert.equal(a.level, "critical");
  assert.equal(a.findings[0]?.level, "critical");
  assert.match(a.findings[0]?.title ?? "", /\/data/);
  assert.equal(a.findings.length, 3);
});

test("swap use warns only when swap exists", () => {
  assert.equal(assess(entry({ swapTotalKb: 0, swapUsedKb: 0 }), [fs("/", 1, 99)]).level, "ok");
  assert.equal(assess(entry({ swapTotalKb: 100, swapUsedKb: 60 }), [fs("/", 1, 99)]).level, "warn");
});

test("missing values are reported, not guessed", () => {
  const a = assess(entry({ cpu: null }), []);
  assert.equal(a.level, "ok");
  assert.deepEqual(a.unknown, ["CPU (needs two samples)", "disk space"]);
});
