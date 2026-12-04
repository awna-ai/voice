<script setup lang="ts">
import type { Assistant } from '../../types/generated/Assistant'
import type { Role } from '../../types/generated/Role'
import type { SharedSkill } from '../../types/generated/SharedSkill'
import { count } from './words'

defineProps<{ assistant: Assistant; roles: Role[]; shared: SharedSkill[]; active: string }>()
const emit = defineEmits<{ select: [id: string] }>()
</script>

<template>
  <div class="list-group mb-3" :aria-label="`${assistant.name}'s roles`">
    <button v-for="role in roles" :key="role.id" type="button" class="list-group-item list-group-item-action" :class="{ active: active === role.id }" :aria-current="active === role.id ? 'true' : undefined" @click="emit('select', role.id)">
      <div class="fw-bold">{{ role.label }}</div><div class="small" :class="{ 'text-secondary': active !== role.id }">{{ count(role.kinds.length, 'kind') }} · {{ count(role.skills.length, 'skill') }}</div>
    </button>
    <button type="button" class="list-group-item list-group-item-action" :class="{ active: active === 'shared' }" :aria-current="active === 'shared' ? 'true' : undefined" @click="emit('select', 'shared')">
      <div class="fw-bold">Shared skills</div><div class="small" :class="{ 'text-secondary': active !== 'shared' }">{{ count(shared.length, 'skill') }} with no role</div>
    </button>
  </div>
</template>
