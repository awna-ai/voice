<script setup lang="ts">
defineProps<{ kind: 'new' | 'changed' }>()
</script>

<template>
  <span class="badge bg-azure-lt ms-1">{{ kind === 'new' ? 'New' : 'Changed' }}</span>
</template>
