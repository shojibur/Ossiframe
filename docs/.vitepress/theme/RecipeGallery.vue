<script setup lang="ts">
import { computed, nextTick, ref } from "vue";
import data from "./recipes.json";

// Application recipes: combinations of existing modules that `ossiframe-cli new` can generate. The data
// comes from recipes.json, which tools/check-recipes.sh validates against the real generator.
const recipes = data.recipes;
const selectedId = ref(recipes[0].id);
const selected = computed(() => recipes.find((r) => r.id === selectedId.value) ?? recipes[0]);
const copied = ref<"" | "ok" | "failed">("");
const panel = ref<HTMLElement | null>(null);
let timer: ReturnType<typeof setTimeout> | undefined;

const slug = (status: string) => status.toLowerCase().replace(/\s+/g, "-");

async function select(id: string) {
  selectedId.value = id;
  copied.value = "";
  await nextTick();
  // On a narrow screen the command panel is below the whole grid: bring it into view.
  const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  panel.value?.scrollIntoView({ block: "nearest", behavior: reduce ? "auto" : "smooth" });
}

function fallbackCopy(text: string): boolean {
  const area = document.createElement("textarea");
  area.value = text;
  area.setAttribute("readonly", "");
  area.style.position = "fixed";
  area.style.opacity = "0";
  document.body.appendChild(area);
  area.select();
  let ok = false;
  try {
    ok = document.execCommand("copy");
  } catch {
    ok = false;
  }
  document.body.removeChild(area);
  return ok;
}

async function copy() {
  const text = selected.value.command;
  let ok = false;
  try {
    await navigator.clipboard.writeText(text);
    ok = true;
  } catch {
    ok = fallbackCopy(text);
  }
  copied.value = ok ? "ok" : "failed";
  clearTimeout(timer);
  timer = setTimeout(() => (copied.value = ""), 2500);
}
</script>

<template>
  <div class="ossi-recipes">
    <ul class="ossi-recipe-grid" role="list">
      <li v-for="r in recipes" :key="r.id">
        <button
          type="button"
          class="ossi-recipe"
          :class="{ active: r.id === selectedId }"
          :aria-pressed="r.id === selectedId"
          @click="select(r.id)"
        >
          <span class="ossi-recipe-head">
            <span class="ossi-recipe-title">{{ r.title }}</span>
            <span class="ossi-badge" :data-status="slug(r.status)">{{ r.status }}</span>
          </span>
          <span class="ossi-recipe-summary">{{ r.summary }}</span>
          <span class="ossi-recipe-meta">
            <span class="ossi-label">Modules</span>
            <span class="ossi-chips">
              <span v-for="m in r.modules" :key="m" class="ossi-chip">{{ m }}</span>
            </span>
          </span>
          <span class="ossi-recipe-meta">
            <span class="ossi-label">Opt-in flags</span>
            <span class="ossi-chips">
              <span v-for="f in r.flags" :key="f" class="ossi-chip">{{ f }}</span>
              <span v-if="r.flags.length === 0" class="ossi-none">none</span>
            </span>
          </span>
        </button>
      </li>
    </ul>

    <div ref="panel" class="ossi-command" role="region" aria-label="Generator command">
      <div class="ossi-command-head">
        <strong>{{ selected.title }}</strong>
        <button type="button" class="ossi-copy" @click="copy">
          {{ copied === "ok" ? "Copied" : "Copy command" }}
        </button>
      </div>
      <p class="ossi-command-note">{{ selected.statusNote }}</p>
      <pre><code>{{ selected.command }}</code></pre>
      <p v-if="selected.optionalNote" class="ossi-command-note">{{ selected.optionalNote }}</p>
      <p class="ossi-command-note">
        Run it from an Ossiframe checkout and change the folder after <code>new</code> if you like. Add
        <code>--dry-run</code> to preview without writing anything. To build against a published revision, use
        <code>--rev &lt;commit&gt;</code> instead of <code>--ossiframe-local</code>.
      </p>
      <span class="ossi-sr" role="status" aria-live="polite">
        {{ copied === "ok" ? "Command copied to the clipboard" : copied === "failed" ? "Copy failed. Select the command and copy it." : "" }}
      </span>
    </div>
  </div>
</template>
