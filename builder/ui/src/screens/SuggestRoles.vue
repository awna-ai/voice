<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useBackend } from '../backend'
import { failureMessage } from '../failure'
import type { Assistant } from '../types/generated/Assistant'
import type { Roles } from '../types/generated/Roles'
import RolesTable from './roles/RolesTable.vue'
import RolesCheck from './roles/RolesCheck.vue'
import RolesEditor from './roles/RolesEditor.vue'
import { nextStep, suggestionIntro, suggestionKinds, suggestionSkills, words } from './roles/words'
const props = defineProps<{ assistant: Assistant; next?: boolean }>()
const emit = defineEmits<{ used: [roles: Roles] }>()
const backend = useBackend()
const suggestion = ref<Roles>()
const loading = ref(true)
const error = ref('')
const changing = ref(false)
const editorOpened = ref(false)
const saving = ref(false)
const accepting = ref(false)
const active = ref<string>()
const editor = ref<InstanceType<typeof RolesEditor>>()
async function load() {
  loading.value = true; error.value = ''
  try { suggestion.value = await backend.suggestRoles({ slug: props.assistant.slug }) }
  catch (failure) { error.value = failureMessage(failure, words.rolesReadFailure) }
  finally { loading.value = false }
}
onMounted(load)
function saved(roles: Roles) {
  suggestion.value = roles
  if (accepting.value) emit('used', roles)
}
async function use() {
  if (!suggestion.value || saving.value || !suggestion.value.editable) return
  error.value = ''; saving.value = true
  try {
    const value = await backend.saveRoles({ slug: props.assistant.slug, version: suggestion.value.version, skillsDir: suggestion.value.skillsDir, roles: suggestion.value.roles.map(({ id, label, kinds, skills }) => ({ id, label, kinds, skills })), shared: suggestion.value.shared, taste: null })
    emit('used', value)
  } catch (failure) { error.value = failureMessage(failure, words.rolesSaveFailure) }
  finally { saving.value = false }
}
async function useChanged() {
  accepting.value = true
  try { await editor.value?.useRoles() }
  finally { accepting.value = false }
}
function change(id?: string) { active.value = id; editorOpened.value = true; changing.value = true }
</script>
<template>
  <div v-if="loading" class="spinner-border" role="status"><span class="visually-hidden">{{ words.drawingRoles }}</span></div>
  <template v-else>
    <div v-if="error" class="alert alert-danger" role="alert">{{ error }} <button v-if="!suggestion" type="button" class="btn btn-outline-secondary" @click="load">Try again</button></div>
    <template v-if="suggestion">
      <section v-if="!changing" class="card">
        <div class="card-body p-5">
          <div class="d-flex align-items-center mb-3"><h2 class="mb-0">{{ assistant.name }}'s roles</h2></div>
          <p>{{ suggestionIntro(assistant.name, suggestion.roles.length) }}</p>
          <div v-if="!suggestion.editable && suggestion.notEditable" class="alert alert-info" role="alert">{{ suggestion.notEditable }}</div>
          <RolesTable :assistant="assistant" :roles="suggestion.roles" :taste="false" change @change="change" />
          <div class="mt-2 mb-4"><RolesCheck :assistant="assistant" :roles="suggestion.roles" :check="suggestion.check" @assign="change('shared')" /></div>
          <details class="mb-4" open><summary>How Voice drew these</summary><ul class="mt-2 mb-0">
            <li>{{ words.usualRoles }}</li>
            <li>{{ suggestionKinds(assistant.name, suggestion.kinds.length) }}</li>
            <li>{{ suggestionSkills(suggestion.skillsOnComputer.length) }}</li>
            <li>{{ words.historyUnread }}</li>
          </ul></details>
          <div class="btn-list"><button type="button" class="btn btn-primary" :disabled="saving || !suggestion.editable" @click="use">Use these roles</button><button type="button" class="btn btn-outline-secondary" :disabled="saving" @click="change()">Change them first</button></div>
          <p v-if="next" class="text-secondary mt-2 mb-0">{{ nextStep(assistant.name) }}</p>
        </div>
      </section>
      <RolesEditor v-if="editorOpened" v-show="changing" ref="editor" :assistant="assistant" :roles="suggestion" mode="suggestion" :initial-active="active" @saved="saved">
        <template #footer="{ disabled }"><div class="btn-list border-top pt-4 mt-4"><button type="button" class="btn btn-primary" :disabled="disabled" @click="useChanged">Use these roles</button><button type="button" class="btn btn-outline-secondary" :disabled="disabled" @click="changing = false">Back to the suggestion</button></div><p v-if="next" class="text-secondary mt-2 mb-0">{{ words.nextPermission }}</p></template>
      </RolesEditor>
    </template>
  </template>
</template>
