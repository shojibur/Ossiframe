<script setup lang="ts">
import { onMounted, ref, watch } from "vue";
import { useData } from "vitepress";

// Renders one Mermaid diagram on the client. The source comes from a ```mermaid fence in the docs.
const props = defineProps<{ code: string }>();
const { isDark } = useData();
const svg = ref("");
const failed = ref(false);
const source = decodeURIComponent(props.code);
let seq = 0;

async function render() {
  const { default: mermaid } = await import("mermaid");
  mermaid.initialize({
    startOnLoad: false,
    securityLevel: "strict",
    theme: isDark.value ? "dark" : "neutral",
    // Mermaid measures labels with this font, so it must be a real font stack, not "inherit".
    fontFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", system-ui, sans-serif',
  });
  try {
    seq += 1;
    const id = `mermaid-${Math.random().toString(36).slice(2)}-${seq}`;
    svg.value = (await mermaid.render(id, source)).svg;
    failed.value = false;
  } catch {
    failed.value = true;
  }
}

onMounted(render);
watch(isDark, render);
</script>

<template>
  <div class="ossi-mermaid">
    <!-- eslint-disable-next-line vue/no-v-html -- Mermaid output, rendered with securityLevel "strict". -->
    <div v-if="!failed" v-html="svg" />
    <pre v-else><code>{{ source }}</code></pre>
  </div>
</template>
