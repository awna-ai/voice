<script setup lang="ts">
import { ref } from 'vue'
import { useBackend } from '../../backend'
import { failureMessage } from '../../failure'

const emit = defineEmits<{ started: [] }>()
const backend = useBackend()
const starting = ref(false)
const error = ref('')
async function start() {
  starting.value = true
  error.value = ''
  try {
    await backend.radioStart()
    emit('started')
  } catch (failure) {
    error.value = failureMessage(failure, "Voice couldn't start Radio. Try again.")
  } finally {
    starting.value = false
  }
}
</script>

<template>
  <div class="mb-3">
    <p class="alert alert-warning" role="alert">Panels need Radio, and Radio isn't running on this computer.</p>
    <p v-if="error" class="alert alert-danger" role="alert">{{ error }}</p>
    <button type="button" class="btn btn-primary" :disabled="starting" @click="start">{{ starting ? 'Starting Radio…' : 'Start Radio' }}</button>
  </div>
</template>
