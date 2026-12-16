<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useBackend } from '../../backend'
import { failureMessage } from '../../failure'
import type { Assistant } from '../../types/generated/Assistant'
import type { ProviderKind } from '../../types/generated/ProviderKind'
import type { ProviderSetting } from '../../types/generated/ProviderSetting'

const props = defineProps<{ assistant: Assistant, busy?: boolean }>()
const emit = defineEmits<{ loaded: [setting: ProviderSetting], changed: [setting: ProviderSetting], unavailable: [] }>()
const backend = useBackend()
const setting = ref<ProviderSetting>()
const pick = ref<ProviderKind | null>(null)
const loading = ref(true)
const saving = ref(false)
const error = ref('')
const savedMessage = ref('')
const cannotSave = computed(() => props.busy || loading.value || saving.value || !setting.value || !pick.value
  || pick.value === setting.value.chosen || (pick.value === 'self-hosted' && !setting.value.server)
  || (pick.value === 'command' && !setting.value.command))
function name(provider: ProviderKind): string {
  if (provider === 'hosted') return 'your hosted AI service'
  return provider === 'claude-code' ? 'Claude Code' : provider === 'command' ? 'your own command' : 'your model server'
}
function show(answer: ProviderSetting) {
  setting.value = answer
  pick.value = answer.chosen ?? answer.inUse
}
onMounted(async () => {
  try {
    const answer = await backend.assistantProvider({ slug: props.assistant.slug })
    show(answer)
    emit('loaded', answer)
  } catch (failure) {
    emit('unavailable')
    error.value = failureMessage(failure, "Voice couldn't read which AI this assistant uses. Close it and open it again.")
  } finally {
    loading.value = false
  }
})
async function save() {
  if (cannotSave.value || !pick.value) return
  const selected = pick.value
  saving.value = true
  error.value = ''
  savedMessage.value = ''
  try {
    const answer = await backend.setAssistantProvider({ slug: props.assistant.slug, provider: selected })
    show(answer)
    savedMessage.value = `Saved. ${props.assistant.name} now uses ${name(answer.chosen ?? selected)}.`
    emit('changed', answer)
  } catch (failure) {
    error.value = failureMessage(failure, "Voice couldn't save the choice. Try again.")
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <section class="card">
    <div class="card-body p-5">
      <h2 id="provider-heading" class="mb-3">Which AI it uses</h2>
      <p v-if="loading">Reading which AI this assistant uses…</p>
      <div v-if="error" class="alert alert-danger" role="alert">{{ error }}</div>
      <fieldset :disabled="busy || loading || saving || !setting" aria-labelledby="provider-heading">
        <label class="form-check mb-3">
          <input v-model="pick" class="form-check-input" type="radio" name="provider" value="claude-code" />
          <span class="form-check-label">Claude Code</span>
          <span class="form-check-description">Your own Claude Code, signed in below.</span>
        </label>
        <label class="form-check mb-3">
          <input v-model="pick" class="form-check-input" type="radio" name="provider" value="self-hosted" :disabled="!setting?.server" aria-describedby="provider-server-help" />
          <span class="form-check-label">Your model server</span>
          <span v-if="setting?.server" id="provider-server-help" class="form-check-description">{{ setting.server.model }} at {{ setting.server.address }}, {{ setting.server.network ? 'on your own network.' : 'on this computer.' }} Nothing goes to an AI company.</span>
          <span v-else id="provider-server-help" class="form-check-description">Set up a model server for this assistant first. For now that is done in the terminal, with voice self-hosted set.</span>
        </label>
        <label class="form-check mb-3">
          <input v-model="pick" class="form-check-input" type="radio" name="provider" value="command" :disabled="!setting?.command" aria-describedby="provider-command-help" />
          <span class="form-check-label">Your own command</span>
          <span v-if="setting?.command" id="provider-command-help">
            <span v-if="setting.command.reach === 'own-machines'" class="form-check-description">{{ setting.command.program }}, running {{ setting.command.model }}. You said it runs on your own computers. Voice can't check that.</span>
            <span v-else class="form-check-description">{{ setting.command.program }}, running {{ setting.command.model }}. It sends what it reads to an AI company{{ setting.command.consentedOn ? `, which you agreed to on ${setting.command.consentedOn}` : '' }}.</span>
            <span class="form-check-description"><strong>Voice can't make your command tool-less.</strong> It runs as you, with your files, so if it starts an AI agent that can use tools, what a step's records say could lead that agent to read or change your files. Use a command that only answers, or one that keeps its agent to a read-only sandbox.</span>
          </span>
          <span v-else id="provider-command-help" class="form-check-description">Set up your own command for this assistant first. For now that is done in the terminal, with voice provider command set.</span>
        </label>
      </fieldset>
      <p v-if="setting && !setting.chosen && setting.inUse">You haven't chosen yet, so Voice uses {{ name(setting.inUse) }} for now.</p>
      <button type="button" class="btn btn-primary" :disabled="cannotSave" @click="save">Use this</button>
      <p v-if="savedMessage" class="mt-3 mb-0" role="status">{{ savedMessage }}</p>
    </div>
  </section>
</template>
