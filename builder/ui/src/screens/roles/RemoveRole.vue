<script setup lang="ts">
import { ref } from 'vue'
import type { Assistant } from '../../types/generated/Assistant'
import type { Role } from '../../types/generated/Role'
import { removalKinds, removalSkills, roleName, words } from './words'
const props = defineProps<{ assistant: Assistant; role: Role; roles: Role[]; disabled: boolean }>()
const emit = defineEmits<{ remove: [target: string]; cancel: [] }>()
const target = ref(props.roles.find(role => role.id !== props.role.id)?.id ?? '')
</script>
<template>
  <div class="card">
    <div class="card-status-top bg-danger"></div>
    <div class="card-body">
      <h3 class="mb-2">Remove {{ roleName(assistant, role) }}?</h3>
      <p>{{ removalKinds(role.label, role.kinds.length) }} <span v-for="kind in role.kinds" :key="kind" class="badge bg-secondary-subtle text-secondary-emphasis fw-normal me-1 mb-1">{{ kind }}</span>. {{ words.removalHelp }}</p>
      <p v-if="role.skills.length">{{ removalSkills(role.skills.length) }} <code v-for="skill in role.skills" :key="skill" class="me-1">{{ skill }}</code>.</p>
      <label for="move-to" class="form-label">Move them to</label>
      <select id="move-to" v-model="target" aria-label="Move them to" class="form-select mb-3" :disabled="disabled"><option v-for="other in roles.filter(item => item.id !== role.id)" :key="other.id" :value="other.id">{{ roleName(assistant, other) }}</option></select>
      <p v-if="role.taste" class="text-secondary mb-0">{{ words.tasteStays }}</p>
      <p v-else class="text-secondary mb-0">{{ words.noRemovedTaste }}</p>
    </div>
    <div class="card-footer d-flex justify-content-end gap-2">
      <button type="button" class="btn btn-outline-secondary" :disabled="disabled" @click="emit('cancel')">Cancel</button>
      <button type="button" class="btn btn-danger" :disabled="disabled || !target" @click="emit('remove', target)">Remove {{ role.label }}</button>
    </div>
  </div>
</template>
