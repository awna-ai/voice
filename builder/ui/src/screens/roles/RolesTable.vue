<script setup lang="ts">
import type { Assistant } from '../../types/generated/Assistant'
import type { Role } from '../../types/generated/Role'
import { roleName, tasteSize } from './words'

withDefaults(defineProps<{ assistant: Assistant; roles: Role[]; change?: boolean; taste?: boolean }>(), { change: false, taste: true })
const emit = defineEmits<{ change: [id: string] }>()
</script>

<template>
  <div class="table-responsive border rounded">
    <table class="table table-sm table-vcenter card-table mb-0">
      <thead><tr><th>Role</th><th>Kinds of decision</th><th>Skills</th><th v-if="taste">Taste notes</th><th v-if="change"><span class="visually-hidden">Change</span></th></tr></thead>
      <tbody>
        <tr v-for="role in roles" :key="role.id">
          <td class="fw-bold text-nowrap">{{ roleName(assistant, role) }}</td>
          <td><span v-for="kind in role.kinds" :key="kind" class="badge bg-secondary-subtle text-secondary-emphasis fw-normal me-1 mb-1">{{ kind }}</span></td>
          <td class="small text-break"><template v-if="role.skills.length">{{ role.skills.join(', ') }}</template><span v-else class="text-secondary">None</span></td>
          <td v-if="taste" class="small"><template v-if="role.taste"><code>{{ role.taste.file }}</code><div class="text-secondary">{{ tasteSize(role.taste) }}</div></template><span v-else class="text-secondary">None yet</span></td>
          <td v-if="change" class="text-end"><button type="button" class="btn btn-sm btn-outline-secondary" @click="emit('change', role.id)">Change</button></td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
