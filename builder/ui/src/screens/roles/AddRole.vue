<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { Assistant } from '../../types/generated/Assistant'
import type { Role } from '../../types/generated/Role'
import type { RoleInput } from '../../types/generated/RoleInput'
import type { SharedSkill } from '../../types/generated/SharedSkill'
import SkillSearch from './SkillSearch.vue'
import { roleHelp, roleName, words } from './words'
const props = defineProps<{ assistant: Assistant; roles: Role[]; shared: SharedSkill[]; skills: string[]; disabled: boolean; error?: string; opener?: HTMLElement }>()
const emit = defineEmits<{ add: [role: RoleInput]; cancel: [] }>()
const dialog = ref<HTMLElement>()
const nameInput = ref<HTMLInputElement>()
const label = ref('')
const kinds = ref<string[]>([])
const skills = ref<string[]>([])
const role = computed(() => ({ id: null, label: label.value, kinds: kinds.value, skills: skills.value }))
const before = props.opener ?? (document.activeElement instanceof HTMLElement ? document.activeElement : null)
const hadModalOpen = document.body.classList.contains('modal-open')
const background = before?.closest<HTMLElement>('.page') ?? null
let wasInert = false
onMounted(() => {
  document.body.classList.add('modal-open')
  if (background) { wasInert = background.inert; background.inert = true }
  nameInput.value?.focus()
})
onUnmounted(() => {
  if (!hadModalOpen) document.body.classList.remove('modal-open')
  if (background) background.inert = wasInert
  before?.focus()
})
function keydown(event: KeyboardEvent) {
  if (event.key === 'Escape' && !props.disabled) { event.preventDefault(); emit('cancel') }
  if (event.key !== 'Tab') return
  const controls = dialog.value?.querySelectorAll<HTMLElement>('input:not(:disabled), select:not(:disabled), button:not(:disabled)')
  const first = controls?.[0]
  const last = controls?.[controls.length - 1]
  if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last?.focus() }
  if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first?.focus() }
}
function addKind(event: Event) { const select = event.target as HTMLSelectElement; if (select.value) kinds.value.push(select.value); select.value = '' }
function skillOrigin(skill: string) {
  const owner = props.roles.find(item => item.skills.includes(skill))
  if (owner) return `moves here from ${owner.label}`
  return props.shared.some(item => item.skill === skill) ? 'moves here from shared skills' : 'new on this computer'
}
</script>
<template>
  <Teleport to="body">
    <div ref="dialog" class="modal modal-blur show d-block" tabindex="-1" role="dialog" aria-modal="true" aria-labelledby="add-role-title" @keydown="keydown" @click.self="!disabled && emit('cancel')">
      <div class="modal-dialog modal-lg modal-dialog-centered"><div class="modal-content">
        <div class="modal-header"><h2 id="add-role-title" class="modal-title">Add a role to {{ assistant.name }}</h2><button type="button" class="btn-close" aria-label="Close" :disabled="disabled" @click="emit('cancel')"></button></div>
        <div class="modal-body">
          <div v-if="error" class="alert alert-danger" role="alert">{{ error }}</div>
          <label for="new-role" class="form-label">Role name</label>
          <input id="new-role" ref="nameInput" v-model="label" type="text" class="form-control" maxlength="40" :disabled="disabled" aria-describedby="new-role-help">
          <div id="new-role-help" class="form-hint mb-4">{{ roleHelp(assistant.name, label || 'Role') }}</div>
          <h3 class="h4 mb-1">Kinds of decision</h3>
          <div v-for="kind in kinds" :key="kind" class="d-flex flex-wrap align-items-center justify-content-between gap-2 border-bottom py-2"><span class="badge bg-secondary-subtle text-secondary-emphasis fw-normal me-1 mb-1">{{ kind }}</span><span class="small text-secondary">moves here from {{ roles.find(item => item.kinds.includes(kind))?.label }}</span><button type="button" class="btn btn-sm btn-outline-secondary" :disabled="disabled" @click="kinds = kinds.filter(item => item !== kind)">Undo</button></div>
          <label for="new-kind" class="form-label mt-2">Add a kind of decision</label>
          <select id="new-kind" class="form-select mb-4" :disabled="disabled" @change="addKind"><option value="">{{ words.moveKind }}</option><optgroup v-for="other in roles" :key="other.id" :label="roleName(assistant, other)"><option v-for="kind in other.kinds.filter(item => !kinds.includes(item))" :key="kind" :value="kind">{{ kind }} (now in {{ other.label }})</option></optgroup></select>
          <h3 class="h4 mb-1">Skills</h3>
          <div v-for="skill in skills" :key="skill" class="d-flex flex-wrap align-items-center justify-content-between gap-2 border-bottom py-2"><code>{{ skill }}</code><span class="small text-secondary">{{ skillOrigin(skill) }}</span><button type="button" class="btn btn-sm btn-outline-secondary" :disabled="disabled" @click="skills = skills.filter(item => item !== skill)">Undo</button></div>
          <label for="new-skill" class="form-label mt-2">Add a skill</label>
          <SkillSearch id="new-skill" label="Add a skill" :roles="roles" :shared="shared" :skills="props.skills" :exclude="skills" :disabled="disabled" @select="!skills.includes($event) && skills.push($event)" />
          <div class="form-hint mb-3">{{ words.addRoleHelp }}</div>
          <p class="text-secondary mb-0">{{ words.newRoleTaste }}</p>
        </div>
        <div class="modal-footer"><button type="button" class="btn btn-outline-secondary" :disabled="disabled" @click="emit('cancel')">Cancel</button><button type="button" class="btn btn-primary" :disabled="disabled || !label.trim()" @click="emit('add', role)">Add the role</button></div>
      </div></div>
    </div>
    <div class="modal-backdrop show"></div>
  </Teleport>
</template>
