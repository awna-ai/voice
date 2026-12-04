<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import type { Assistant } from '../../types/generated/Assistant'
import type { Roles } from '../../types/generated/Roles'
import type { RoleInput } from '../../types/generated/RoleInput'
import type { TasteInput } from '../../types/generated/TasteInput'
import RolesCheck from './RolesCheck.vue'
import RoleList from './RoleList.vue'
import RoleEditor from './RoleEditor.vue'
import RemoveRole from './RemoveRole.vue'
import SharedSkills from './SharedSkills.vue'
import AddRole from './AddRole.vue'
import { intro, tasteChangedTail } from './words'
import { useRolesDraft } from './useRolesDraft'
const props = defineProps<{ assistant: Assistant; roles: Roles; mode: 'manage' | 'suggestion'; initialActive?: string }>()
const emit = defineEmits<{ saved: [roles: Roles] }>()
const using = ref(false)
const refusedTaste = ref<Record<string, boolean>>({})
const savedTaste = ref<Record<string, string>>({})
const pendingTaste = ref<Record<string, TasteInput>>({})
const { baseline, roles, shared, check, error, locked, changed, moveKind, moveSkill, save } = useRolesDraft(props, value => { if (!using.value) emit('saved', value) })
const active = ref(props.initialActive ?? props.roles.roles[0]?.id ?? 'shared')
watch(() => props.initialActive, value => { if (value) active.value = value })
const selected = computed(() => roles.value.find(role => role.id === active.value))
const adding = ref(false)
const removing = ref(false)
const addButton = ref<HTMLButtonElement>()
const rolePanel = ref<InstanceType<typeof RoleEditor>>()
async function closeAdd() { adding.value = false; await nextTick(); addButton.value?.focus() }
function skill(skill: string, target: string) { if (locked.value) return; moveSkill(skill, target); active.value = target }
function reason(skill: string, value: string) {
  if (locked.value) return
  const item = shared.value.find(item => item.skill === skill)
  if (item) item.reason = value
  else shared.value.push({ skill, reason: value })
}
async function remove(target: string) {
  if (!selected.value || locked.value) return
  const removed = selected.value
  const recipient = roles.value.find(role => role.id === target)
  if (!recipient) return
  recipient.kinds.push(...removed.kinds)
  recipient.skills.push(...removed.skills)
  roles.value = roles.value.filter(role => role.id !== removed.id)
  delete pendingTaste.value[removed.id]
  removing.value = false
  active.value = target
  await save()
}
async function add(role: RoleInput) {
  if (locked.value) return
  const inputs: RoleInput[] = roles.value.map(item => ({ id: item.id, label: item.label, kinds: item.kinds.filter(kind => !role.kinds.includes(kind)), skills: item.skills.filter(skill => !role.skills.includes(skill)) }))
  inputs.push(role)
  const previousShared = shared.value
  shared.value = shared.value.filter(item => !role.skills.includes(item.skill))
  if (await save(null, inputs)) {
    active.value = roles.value.find(item => !props.roles.roles.some(old => old.id === item.id))?.id ?? roles.value.at(-1)?.id ?? 'shared'
    await closeAdd()
  } else shared.value = previousShared
}
function updateTaste(id: string, taste: TasteInput | null) {
  if (taste) pendingTaste.value[id] = taste
  else delete pendingTaste.value[id]
}
async function saveRole(taste: TasteInput | null) {
  const saved = await save(taste)
  if (taste) {
    if (saved) { savedTaste.value[taste.id] = taste.text; delete pendingTaste.value[taste.id]; delete refusedTaste.value[taste.id] }
    else refusedTaste.value[taste.id] = error.value.endsWith(tasteChangedTail)
  }
  return saved
}
async function useRoles() {
  if (locked.value || using.value) return
  const activeTaste = rolePanel.value?.hasUnsavedTaste() ? rolePanel.value.pendingTaste() : null
  if (activeTaste) pendingTaste.value[activeTaste.id] = activeTaste
  using.value = true
  try {
    const tastes = Object.values(pendingTaste.value)
    if (!tastes.length && !await save()) return
    for (const taste of tastes) {
      if (!await saveRole(taste)) return
    }
    emit('saved', baseline.value)
  } finally { using.value = false }
}
defineExpose({ useRoles })
</script>
<template>
  <section class="card">
    <div class="card-body p-5">
      <div class="d-flex align-items-center mb-3"><h2 class="mb-0">{{ mode === 'suggestion' ? 'Change ' : '' }}{{ assistant.name }}'s roles</h2></div>
      <p>{{ intro(assistant.name) }}</p>
      <div v-if="!baseline.editable && baseline.notEditable" class="alert alert-info" role="alert">{{ baseline.notEditable }}</div>
      <div v-if="error" class="alert alert-danger" role="alert">{{ error }}</div>
      <div class="mb-4"><RolesCheck :assistant="assistant" :check="check" :roles="roles" :place="active === 'shared' ? 'shared' : 'editor'" :disabled="locked" @move="skill" /></div>
      <div class="row g-4">
        <div class="col-4">
          <RoleList :assistant="assistant" :roles="roles" :shared="shared" :active="active" @select="active = $event; removing = false" />
          <button ref="addButton" type="button" class="btn btn-outline-primary w-100" :disabled="locked" @click="adding = true">Add a role</button>
        </div>
        <div class="col-8">
          <SharedSkills v-if="active === 'shared'" :assistant="assistant" :roles="roles" :shared="shared" :original-shared="baseline.shared" :skills="baseline.skillsOnComputer" :disabled="locked" @move="skill" @reason="reason" @save="save()" />
          <RemoveRole v-else-if="selected && removing" :assistant="assistant" :role="selected" :roles="roles" :disabled="locked" @remove="remove" @cancel="removing = false" />
          <KeepAlive><RoleEditor v-if="selected && !removing && active !== 'shared'" ref="rolePanel" :key="selected.id" :assistant="assistant" :role="selected" :roles="roles" :original-roles="baseline.roles" :shared="shared" :skills="baseline.skillsOnComputer" :original="baseline.roles.find(item => item.id === selected?.id)" :saved-taste="savedTaste[selected.id]" :taste-refused="refusedTaste[selected.id]" @reloaded="delete refusedTaste[$event]" :changed="changed(selected)" :disabled="locked" @rename="!locked && (selected.label = $event)" @kind="moveKind" @skill="skill" @taste="updateTaste" @save="saveRole" @remove="removing = true" /></KeepAlive>
        </div>
      </div>
      <slot name="footer" :save="useRoles" :disabled="locked" />
    </div>
  </section>
  <AddRole v-if="adding" :assistant="assistant" :roles="roles" :shared="shared" :skills="baseline.skillsOnComputer" :disabled="locked" :error="error" :opener="addButton" @add="add" @cancel="closeAdd" />
</template>
