<script setup lang="ts">
import type { RefreshPoint } from '../../types/generated/RefreshPoint'

defineProps<{ points: RefreshPoint[] }>()
</script>

<template>
  <div v-for="(point, index) in points" :key="index" class="mb-3">
    <h4>{{ (index + 1).toLocaleString() }}. {{ point.why }}</h4>
    <div class="row">
      <div class="col-6">
        <small class="text-secondary">Before</small>
        <ul v-if="point.before.length" class="list-unstyled"><li v-for="(line, n) in point.before" :key="n">{{ line }}</li></ul>
        <p v-else class="text-secondary">Nothing: this is new.</p>
      </div>
      <div class="col-6">
        <small class="text-secondary">After</small>
        <ul v-if="point.after.length" class="list-unstyled"><li v-for="(line, n) in point.after" :key="n">{{ line }}</li></ul>
        <p v-else class="text-secondary">Taken out.</p>
      </div>
    </div>
  </div>
</template>
