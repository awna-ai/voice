<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { RadioScreen, radioTransport, type RadioTab } from 'radio-ui'
import { useBackend } from '../backend'
import { failureMessage } from '../failure'

const backend = useBackend()
radioTransport.provideBackend({ call: (op, request = {}) => backend.radioCall({ op, request }) })

const person = ref('')
const error = ref('')
const starting = ref(false)
const tab = ref<RadioTab>('rooms')
/** A new key draws the screen again, so it reads the Radio that was just started. */
const started = ref(0)
const words = computed(() => ({ deliberations: 'Panels', deliberation: 'Panel', thisComputer: 'this computer', person: person.value }))

onMounted(async () => {
  try {
    person.value = await backend.radioPerson()
  } catch (failure) {
    error.value = failureMessage(failure, "Voice couldn't open Radio. Go back and open it again.")
  }
})
async function start() {
  if (starting.value) return
  starting.value = true
  error.value = ''
  try {
    await backend.radioStart()
    started.value += 1
  } catch (failure) {
    error.value = failureMessage(failure, "Voice couldn't start Radio. Try again.")
  } finally {
    starting.value = false
  }
}
async function showLog() {
  error.value = ''
  try {
    await backend.radioShowLog()
  } catch (failure) {
    error.value = failureMessage(failure, "Voice couldn't show Radio's log.")
  }
}
</script>

<template>
  <section>
    <h1 class="h2 mb-4">Radio</h1>
    <div v-if="error" class="alert alert-danger" role="alert">{{ error }}</div>
    <p v-if="starting" class="text-secondary" role="status">Starting Radio…</p>
    <RadioScreen v-if="person" :key="started" v-model:tab="tab" :words="words" :on-start-radio="start" :on-restart-radio="backend.radioRestart" :on-open-log="showLog" />
    <p v-else-if="!error" class="text-secondary" role="status">Opening Radio…</p>
  </section>
</template>
