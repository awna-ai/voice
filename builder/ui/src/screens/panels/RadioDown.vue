<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useBackend } from '../../backend'
import { failureMessage } from '../../failure'
import { radioIsStarting, startRadio } from './startRadio'
import { RADIO_NEEDED } from './words'

const emit = defineEmits<{ started: [] }>()
const backend = useBackend()
const starting = ref(false)
const error = ref('')
async function start() {
  starting.value = true
  error.value = ''
  try {
    await startRadio(backend)
    emit('started')
  } catch (failure) {
    error.value = failureMessage(failure, "Voice couldn't start Radio. Try again.")
  } finally {
    starting.value = false
  }
}
onMounted(() => {
  if (radioIsStarting(backend)) void start()
})
</script>

<template>
  <div class="mb-3">
    <p class="alert alert-warning" role="alert">{{ RADIO_NEEDED }}</p>
    <p v-if="error" class="alert alert-danger" role="alert">{{ error }}</p>
    <slot />
    <button type="button" class="btn btn-primary" :disabled="starting" @click="start">{{ starting ? 'Starting Radio…' : 'Start Radio' }}</button>
  </div>
</template>
