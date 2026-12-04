<script setup lang="ts">
import { computed, ref } from 'vue'
import type { Role } from '../../types/generated/Role'
import type { SharedSkill } from '../../types/generated/SharedSkill'
import { words } from './words'
const props = defineProps<{ id?: string; label: string; roles: Role[]; shared: SharedSkill[]; skills: string[]; exclude?: string[]; current?: string; disabled?: boolean }>()
const emit = defineEmits<{ select: [skill: string] }>()
const query = ref('')
const matches = computed(() => query.value.trim() ? [...new Set([...props.skills, ...props.roles.flatMap(role => role.skills), ...props.shared.map(item => item.skill)])].filter(skill => skill.toLowerCase().includes(query.value.toLowerCase()) && !props.exclude?.includes(skill) && !props.roles.find(role => role.id === props.current)?.skills.includes(skill) && !(props.current === 'shared' && props.shared.some(item => item.skill === skill))) : [])
function location(skill: string) {
  const role = props.roles.find(role => role.skills.includes(skill))
  return role ? `now in ${role.label} · moves here` : props.shared.some(item => item.skill === skill) ? 'shared · moves here' : 'new on this computer'
}
function select(skill: string) { if (props.disabled) return; emit('select', skill); query.value = '' }
</script>
<template>
  <div class="dropdown">
    <input :id="id" v-model="query" type="search" class="form-control" :aria-label="label" :disabled="disabled" placeholder="Search the skills on this computer" :aria-expanded="matches.length > 0">
    <div v-if="matches.length" class="dropdown-menu show w-100 position-static mt-1">
      <button v-for="skill in matches" :key="skill" type="button" class="dropdown-item d-flex justify-content-between gap-3" :aria-label="skill" :disabled="disabled" @click="select(skill)"><code>{{ skill }}</code><span class="text-secondary small">{{ location(skill) }}</span></button>
    </div>
    <p v-else-if="query.trim()" class="text-secondary small mt-2">{{ words.noMatchingSkills }}</p>
  </div>
</template>
