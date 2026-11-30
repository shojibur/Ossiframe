<script setup lang="ts">
import { computed, nextTick, ref } from "vue";
import { withBase } from "vitepress";
import data from "./recipes.json";

// Application recipes: combinations of existing modules that `ossiframe-cli new` can generate. The data
// comes from recipes.json, which tools/check-recipes.sh validates against the real generator in both modes.
const recipes = data.recipes;
const modes: Record<string, { label: string; suffix: string; note: string }> = data.modes;
const selectedId = ref(recipes[0].id);
const mode = ref<string>(data.defaultMode);
const dryRun = ref(false);
const copied = ref<"" | "generate" | "launch" | "failed">("");
const panel = ref<HTMLElement | null>(null);
let timer: ReturnType<typeof setTimeout> | undefined;

const selected = computed(() => recipes.find((r) => r.id === selectedId.value) ?? recipes[0]);
const generate = computed(
  () => `${selected.value.command} ${modes[mode.value].suffix}${dryRun.value ? " --dry-run" : ""}`,
);
const launch = computed(() => `cd ${selected.value.dir} && ${data.launch}`);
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

async function copy(which: "generate" | "launch") {
  const text = which === "generate" ? generate.value : launch.value;
  let ok = false;
  try {
    await navigator.clipboard.writeText(text);
    ok = true;
  } catch {
    ok = fallbackCopy(text);
  }
  copied.value = ok ? which : "failed";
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
          <span class="ossi-recipe-meta">
            <span class="ossi-label">Verified</span>
            <span class="ossi-chips">
              <span class="ossi-badge" :data-status="slug(r.modulesStatus)">Modules: {{ r.modulesStatus }}</span>
              <span class="ossi-badge" :data-status="slug(r.recipeStatus)">As generated: {{ r.recipeStatus }}</span>
            </span>
          </span>
        </button>
      </li>
    </ul>

    <div ref="panel" class="ossi-command" role="region" aria-label="Generator command">
      <div class="ossi-command-head">
        <strong>{{ selected.title }}</strong>
      </div>

      <fieldset class="ossi-modes">
        <legend>Generation mode</legend>
        <label v-for="(m, key) in modes" :key="key" class="ossi-mode">
          <input v-model="mode" type="radio" name="ossi-mode" :value="key" />
          <span>
            <strong>{{ m.label }}</strong>
            <span class="ossi-mode-note">{{ m.note }}</span>
          </span>
        </label>
      </fieldset>
      <label class="ossi-check">
        <input v-model="dryRun" type="checkbox" />
        <span><strong>Preview only</strong> (<code>--dry-run</code>): shows what would be generated and writes nothing.</span>
      </label>

      <div class="ossi-step">
        <span class="ossi-step-title">1. Generate the app</span>
        <button type="button" class="ossi-copy" @click="copy('generate')">
          {{ copied === "generate" ? "Copied" : "Copy command" }}
        </button>
      </div>
      <pre><code>{{ generate }}</code></pre>

      <div class="ossi-step" :class="{ 'ossi-muted': dryRun }">
        <span class="ossi-step-title">2. Launch the generated app</span>
        <button type="button" class="ossi-copy" @click="copy('launch')">
          {{ copied === "launch" ? "Copied" : "Copy launch command" }}
        </button>
      </div>
      <pre :class="{ 'ossi-muted': dryRun }"><code>{{ launch }}</code></pre>
      <p v-if="dryRun" class="ossi-command-note">
        A dry run writes nothing, so there is no app to launch yet. Turn the preview off and run step 1 first.
      </p>
      <p v-else class="ossi-command-note">
        Run both from an Ossiframe checkout, and change the folder after <code>new</code> if you like. Launching needs the
        prerequisites in <a :href="withBase('/getting-started')">Getting started</a>.
      </p>

      <p class="ossi-command-note"><strong>Modules:</strong> {{ selected.modulesNote }}</p>
      <p class="ossi-command-note"><strong>As a generated app:</strong> {{ data.recipeNote }}</p>
      <p v-if="selected.optionalNote" class="ossi-command-note">{{ selected.optionalNote }}</p>

      <p class="ossi-next">
        Nothing here fits? <a :href="withBase('/custom-modules')">Write your own module</a>. The custom module tutorial
        starts from <code>ossiframe-cli new-module</code> and an example of 77 lines.
      </p>

      <span class="ossi-sr" role="status" aria-live="polite">
        {{
          copied === "generate"
            ? "Generate command copied to the clipboard"
            : copied === "launch"
              ? "Launch command copied to the clipboard"
              : copied === "failed"
                ? "Copy failed. Select the command and copy it."
                : ""
        }}
      </span>
    </div>
  </div>
</template>
