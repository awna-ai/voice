<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useBackend } from '../backend'
import { failureMessage } from '../failure'
import type { Assistant } from '../types/generated/Assistant'
import type { Roles } from '../types/generated/Roles'
import RolesEditor from './roles/RolesEditor.vue'
import SuggestRoles from './SuggestRoles.vue'
import { words } from './roles/words'
const props = defineProps<{ assistant: Assistant; loaded?: Roles; initialActive?: string }>()
const backend = useBackend()
const roles = ref<Roles | undefined>(props.loaded)
const loading = ref(!props.loaded)
const error = ref('')
async function load() {
  loading.value = true; error.value = ''
  try { roles.value = await backend.roles({ slug: props.assistant.slug }) }
  catch (failure) { error.value = failureMessage(failure, words.rolesReadFailure) }
  finally { loading.value = false }
}
onMounted(() => { if (!props.loaded) void load() })
</script>
<template>
  <div v-if="loading" class="spinner-border" role="status"><span class="visually-hidden">{{ words.readingRoles }}</span></div>
  <template v-else-if="error"><div class="alert alert-danger" role="alert">{{ error }}</div><button type="button" class="btn btn-outline-secondary" @click="load">Try again</button></template>
  <RolesEditor v-else-if="roles?.hasMap" :assistant="assistant" :roles="roles" mode="manage" :initial-active="initialActive ?? (roles.check.problems.some(problem => problem.kind === 'unownedSkill') ? 'shared' : undefined)" @saved="roles = $event" />
  <SuggestRoles v-else :assistant="assistant" @used="roles = $event" />
</template>
