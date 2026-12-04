<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useBackend } from '../../backend'
import { failureMessage } from '../../failure'
import type { Assistant } from '../../types/generated/Assistant'
import type { Role } from '../../types/generated/Role'
import type { SharedSkill } from '../../types/generated/SharedSkill'
import type { TasteInput } from '../../types/generated/TasteInput'
import SkillSearch from './SkillSearch.vue'
import { roleName, roleHelp, kindHelp, tasteHelp, tasteFileTail, tasteSize, words } from './words'
const props = defineProps<{ assistant: Assistant; role: Role; roles: Role[]; originalRoles?: Role[]; shared: SharedSkill[]; skills: string[]; original?: Role; savedTaste?: string; tasteRefused?: boolean; changed: boolean; disabled: boolean }>()
const emit = defineEmits<{ rename: [label: string]; kind: [kind: string, target: string]; skill: [skill: string, target: string]; save: [taste: TasteInput | null]; taste: [id: string, taste: TasteInput | null]; reloaded: [id: string]; remove: [] }>()
const backend = useBackend()
const movingKind = ref('')
const movingSkill = ref('')
const editing = ref(false)
const text = ref('')
const loadedText = ref('')
const loadedVersion = ref('')
const submittedText = ref<string | null>(null)
const loading = ref(false)
const error = ref('')
const others = computed(() => props.roles.filter(role => role.id !== props.role.id))
watch(text, () => { if (editing.value) emit('taste', props.role.id, pendingTaste()) })
watch(() => props.role.id, () => { editing.value = false; text.value = ''; loadedText.value = ''; loadedVersion.value = ''; error.value = '' })
watch(() => props.original, () => {
  if (submittedText.value !== null) { loadedText.value = submittedText.value; submittedText.value = null; editing.value = false }
})
watch(() => props.savedTaste, value => {
  if (value !== undefined) { loadedText.value = value; submittedText.value = null; editing.value = false }
})
watch(() => props.disabled, value => { if (!value) submittedText.value = null })
async function editTaste() {
  if (props.disabled || loading.value) return
  error.value = ''
  if (!props.role.taste) { text.value = ''; loadedText.value = ''; loadedVersion.value = ''; editing.value = true; return }
  await reloadTaste()
}
async function reloadTaste() {
  if (props.disabled || loading.value) return
  loading.value = true; error.value = ''
  const id = props.role.id
  try {
    const taste = await backend.readTaste({ slug: props.assistant.slug, id })
    if (props.role.id === id) { text.value = taste.text; loadedText.value = taste.text; loadedVersion.value = taste.version; editing.value = true; emit('taste', id, null); emit('reloaded', id) }
  } catch (failure) { error.value = failureMessage(failure, words.tasteReadFailure) }
  finally { loading.value = false }
}
async function showFile() {
  error.value = ''
  try { await backend.showTasteFile({ slug: props.assistant.slug, id: props.role.id }) }
  catch (failure) { error.value = failureMessage(failure, words.tasteShowFailure) }
}
function moveKind(kind: string, event: Event) { const target = (event.target as HTMLSelectElement).value; if (target) emit('kind', kind, target); movingKind.value = '' }
function moveSkill(skill: string, event: Event) { const target = (event.target as HTMLSelectElement).value; if (target) emit('skill', skill, target); movingSkill.value = '' }
function addKind(event: Event) { const select = event.target as HTMLSelectElement; if (select.value) emit('kind', select.value, props.role.id); select.value = '' }
function save() {
  if (props.disabled || loading.value) return
  const taste = pendingTaste()
  submittedText.value = taste ? taste.text : null
  emit('save', taste)
}
function pendingTaste(): TasteInput | null {
  return hasUnsavedTaste() ? { id: props.role.id, text: text.value, version: loadedVersion.value } : null
}
function hasUnsavedTaste(): boolean {
  return editing.value && text.value !== loadedText.value
}
defineExpose({ pendingTaste, hasUnsavedTaste })
</script>
<template>
  <div class="border rounded p-4">
    <div class="d-flex flex-wrap align-items-center justify-content-between gap-2 mb-3">
      <h3 class="mb-0">{{ roleName(assistant, role) }}</h3>
      <span v-if="changed || text !== loadedText" class="badge bg-warning-subtle text-warning-emphasis">Not saved yet</span>
    </div>
    <fieldset :disabled="disabled || loading">
      <div class="mb-4">
        <label :for="`role-name-${role.id}`" class="form-label">Role name</label>
        <input :id="`role-name-${role.id}`" type="text" class="form-control" aria-label="Role name" :value="role.label" :disabled="disabled || loading" maxlength="40" @input="emit('rename', ($event.target as HTMLInputElement).value)">
        <div class="form-hint">{{ roleHelp(assistant.name, role.label, original?.label) }}</div>
      </div>
      <h4 class="mb-1">Kinds of decision</h4>
      <p class="text-secondary small mb-2">{{ kindHelp(assistant.name) }}</p>
      <div class="mb-2">
        <div v-for="kind in role.kinds" :key="kind" class="d-flex flex-wrap align-items-center justify-content-between gap-2 border-bottom py-2">
          <div><span class="badge bg-secondary-subtle text-secondary-emphasis fw-normal me-1 mb-1">{{ kind }}</span><template v-if="!original?.kinds.includes(kind)"><span class="small text-secondary">moves here from {{ originalRoles?.find(item => item.id !== role.id && item.kinds.includes(kind))?.label || 'its role' }}</span> <span class="badge bg-warning-subtle text-warning-emphasis">Not saved yet</span></template></div>
          <button type="button" class="btn btn-sm btn-outline-secondary" :disabled="disabled || loading" @click="movingKind = movingKind === kind ? '' : kind">Move…</button>
          <select v-if="movingKind === kind" class="form-select form-select-sm" :disabled="disabled || loading" :aria-label="`Move ${kind} to`" @change="moveKind(kind, $event)"><option value="">Choose a role</option><option v-for="other in others" :key="other.id" :value="other.id">{{ roleName(assistant, other) }}</option></select>
        </div>
      </div>
      <label :for="`add-kind-${role.id}`" class="form-label mt-3">Add a kind of decision</label>
      <select :id="`add-kind-${role.id}`" class="form-select mb-4" :disabled="disabled || loading" aria-label="Add a kind of decision" @change="addKind"><option value="">{{ words.moveKind }}</option><optgroup v-for="other in others" :key="other.id" :label="roleName(assistant, other)"><option v-for="kind in other.kinds" :key="kind" :value="kind">{{ kind }} (now in {{ other.label }})</option></optgroup></select>
      <h4 class="mb-1">Skills</h4>
      <p class="text-secondary small mb-2">{{ words.skillsHelp }}</p>
      <div class="mb-2">
        <p v-if="!role.skills.length" class="text-secondary mb-2">{{ words.noSkills }}</p>
        <div v-for="skill in role.skills" :key="skill" class="d-flex flex-wrap align-items-center justify-content-between gap-2 border-bottom py-2">
          <code>{{ skill }}</code><button type="button" class="btn btn-sm btn-outline-secondary" :disabled="disabled || loading" @click="movingSkill = movingSkill === skill ? '' : skill">Move…</button>
          <select v-if="movingSkill === skill" class="form-select form-select-sm" :disabled="disabled || loading" :aria-label="`Move ${skill} to`" @change="moveSkill(skill, $event)"><option value="">Choose a role</option><option v-for="other in others" :key="other.id" :value="other.id">{{ roleName(assistant, other) }}</option><option value="shared">Share with every role</option></select>
        </div>
      </div>
      <label :for="`add-skill-${role.id}`" class="form-label mt-3">Add a skill</label>
      <SkillSearch :id="`add-skill-${role.id}`" label="Add a skill" :roles="roles" :shared="shared" :skills="skills" :current="role.id" :disabled="disabled || loading" @select="emit('skill', $event, role.id)" />
      <div class="form-hint mb-4">{{ words.moveSkillHelp }}</div>
      <h4 class="mb-1">Taste notes</h4>
      <p class="text-secondary small mb-2">{{ tasteHelp(assistant.name) }}</p>
      <div v-if="role.taste" class="d-flex flex-wrap align-items-center gap-3 mb-2">
        <div><code>{{ role.taste.file }}</code><div class="small text-secondary">{{ tasteSize(role.taste) }}</div></div>
        <div class="btn-list"><button v-if="!editing" type="button" class="btn btn-outline-primary" :disabled="disabled || loading" @click="editTaste">Edit taste notes</button><button type="button" class="btn btn-outline-secondary" :disabled="disabled || loading" @click="showFile">Show the file</button></div>
      </div>
      <template v-else-if="!editing"><p class="text-secondary mb-2">{{ words.noTaste }}</p><button type="button" class="btn btn-outline-primary mb-2" :disabled="disabled || loading" @click="editTaste">Write taste notes</button></template>
      <p v-if="loading" role="status">{{ words.readingTaste }}</p>
      <template v-if="editing"><label class="visually-hidden" :for="`role-taste-${role.id}`">Taste notes</label><textarea :id="`role-taste-${role.id}`" v-model="text" :disabled="disabled || loading" class="form-control mb-2" rows="6" :aria-describedby="`taste-help-${role.id}`" /><button v-if="tasteRefused" type="button" class="btn btn-outline-secondary btn-sm mb-2" :disabled="disabled || loading" @click="reloadTaste">Open them again</button><div :id="`taste-help-${role.id}`" class="form-hint mb-2">{{ words.savedAs }} <code>facets/{{ role.id }}.md</code> {{ tasteFileTail(assistant.name) }}</div></template>
      <div v-if="error" class="alert alert-danger" role="alert">{{ error }}</div>
      <div class="d-flex flex-wrap gap-2 border-top pt-3 mt-3">
        <button type="button" class="btn btn-primary" :disabled="disabled || loading" @click="save">Save {{ role.label }}</button>
        <button v-if="roles.length > 1" type="button" class="btn btn-outline-danger ms-auto" :disabled="disabled" @click="emit('remove')">Remove this role</button>
      </div>
    </fieldset>
  </div>
</template>
