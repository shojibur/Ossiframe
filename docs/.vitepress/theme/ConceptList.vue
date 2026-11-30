<script setup lang="ts">
import data from "./recipes.json";

// Ideas that need a custom module. They are concepts only: nothing here is implemented or verified.
// `source` picks the list: "concepts" (larger applications) or "ideas" (small first modules).
const props = defineProps<{ source?: "concepts" | "ideas" }>();
const concepts = props.source === "ideas" ? data.ideas : data.concepts;
const title = (id: string) => data.recipes.find((r) => r.id === id)?.title ?? id;
</script>

<template>
  <ul class="ossi-recipe-grid" role="list">
    <li v-for="c in concepts" :key="c.id">
      <div class="ossi-recipe ossi-concept">
        <span class="ossi-recipe-head">
          <span class="ossi-recipe-title">{{ c.title }}</span>
          <span class="ossi-badge" data-status="concept">Concept</span>
        </span>
        <span class="ossi-recipe-summary">{{ c.idea }}</span>
        <span class="ossi-recipe-meta">
          <span class="ossi-label">Could start from</span>
          <span class="ossi-chips">
            <span v-for="s in c.startsFrom" :key="s" class="ossi-chip">{{ title(s) }}</span>
          </span>
        </span>
        <span class="ossi-recipe-summary"><strong>Custom work:</strong> {{ c.custom }}</span>
      </div>
    </li>
  </ul>
</template>
