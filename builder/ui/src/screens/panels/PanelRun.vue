<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useBackend } from '../../backend'
import { failureMessage } from '../../failure'
import type { ConvenePanelRequest } from '../../types/generated/ConvenePanelRequest'
import type { PanelDetail } from '../../types/generated/PanelDetail'
import type { PanelProgress } from '../../types/generated/PanelProgress'
import type { PanelRan } from '../../types/generated/PanelRan'
import { findingWords, OLD_PANEL, outcomeWords, RADIO_DOWN, statusWords, TIME_LIMITS } from './words'
import PanelResult from './PanelResult.vue'
import RadioDown from './RadioDown.vue'

const props = defineProps<{ id: string | null, start: ConvenePanelRequest | null }>()
const emit = defineEmits<{ running: [boolean], back: [] }>()
const backend = useBackend()
const id = ref(props.id)
const detail = ref<PanelDetail | null>(null)
const loading = ref(props.id !== null)
const running = ref(false)
const stopping = ref(false)
const stopSent = ref(false)
const lines = ref<string[]>([])
const error = ref('')
const readError = ref('')
const info = ref(false)
const steer = ref('')
const radioDown = computed(() => [error.value, readError.value].includes(RADIO_DOWN))
async function load() {
  if (!id.value) return
  loading.value = true
  readError.value = ''
  try {
    detail.value = await backend.panel({ id: id.value })
  } catch (failure) {
    readError.value = failureMessage(failure, "This panel couldn't be read. Try again.")
  } finally {
    loading.value = false
  }
}
async function sendStop() {
  if (!id.value || stopSent.value) return
  stopSent.value = true
  try {
    await backend.stopPanel({ id: id.value })
  } catch (failure) {
    stopSent.value = false
    stopping.value = false
    info.value = false
    error.value = failureMessage(failure, "The panel couldn't be asked to stop. Try again.")
  }
}
function progress(value: PanelProgress) {
  if (!id.value) id.value = value.id
  lines.value.push(value.line)
  if (stopping.value) void sendStop()
}
async function run(call: () => Promise<PanelRan>) {
  if (running.value) return
  running.value = true
  stopping.value = false
  stopSent.value = false
  lines.value = []
  error.value = ''
  readError.value = ''
  info.value = false
  emit('running', true)
  try {
    const result = await call()
    id.value = result.id
    if (result.status === 'stopped') {
      info.value = true
      error.value = 'Stopped. You can carry on from here.'
    }
  } catch (failure) {
    info.value = false
    error.value = failureMessage(failure, 'The panel stopped before it finished. You can carry on from where it stopped.')
  } finally {
    await load()
    running.value = false
    stopping.value = false
    emit('running', false)
  }
}
function stop() {
  if (stopping.value) return
  stopping.value = true
  void sendStop()
}
async function stopSaved() {
  if (!id.value || stopping.value) return
  stopping.value = true
  error.value = ''
  info.value = false
  try {
    await backend.stopPanel({ id: id.value })
    await load()
    if (!readError.value && detail.value?.summary.status === 'running') {
      info.value = true
      error.value = 'Asked it to stop. If it is running in this app, it stops after the turns it is on.'
    }
  } catch (failure) {
    error.value = failureMessage(failure, "The panel couldn't be asked to stop. Try again.")
  } finally {
    stopping.value = false
  }
}
function resume(timeBox: string | null = null, reconsider = false) {
  if (!id.value || (reconsider && !steer.value.trim())) return
  const request = { id: id.value, steer: reconsider ? steer.value.trim() : null, timeBox }
  void run(() => backend.resumePanel(request, progress))
}
/** Asks a panel that never opened, and reads one that did: carrying on is the person's own press. */
function begin() {
  error.value = ''
  const start = props.start
  if (start && !id.value) void run(() => backend.convenePanel(start, progress))
  else void load()
}
onMounted(begin)
</script>

<template>
  <section class="card">
    <div class="card-body">
      <p v-if="loading" role="status">Loading the panel…</p>
      <RadioDown v-if="radioDown" @started="begin">
        <p v-if="!id">Once Radio is running, Voice asks your question.</p>
      </RadioDown>
      <p v-if="readError && readError !== RADIO_DOWN" class="alert alert-danger" role="alert">{{ readError }}</p>
      <div v-if="error && error !== RADIO_DOWN" class="alert" :class="info ? 'alert-info' : 'alert-danger'" role="alert">{{ error }}</div>
      <div v-if="lines.length" class="overflow-auto" style="max-height: 16rem">
        <ul class="list-unstyled" aria-live="polite">
          <li v-for="(line, index) in lines" :key="index" class="text-break" style="white-space: pre-wrap">{{ line }}</li>
        </ul>
      </div>
      <template v-if="running">
        <button type="button" class="btn btn-outline-danger" :disabled="stopping" @click="stop">{{ stopping ? 'Stopping…' : 'Stop for now' }}</button>
        <p class="text-secondary">Stopping lets the assistants finish the turns they are on. You can carry on later.</p>
      </template>
      <template v-if="detail">
        <h2 class="text-break" style="white-space: pre-wrap">{{ detail.summary.question }}</h2>
        <p v-if="!running">{{ statusWords(detail.summary.status, detail.summary.round, detail.summary.readOnly) }}</p>
        <p class="text-break">{{ detail.seats.join(', ') }}</p>
        <p v-if="detail.leftOut && !lines.includes(detail.leftOut)">{{ detail.leftOut }}</p>
        <div v-for="round in detail.rounds" :key="round.round" class="mb-3">
          <p>Round {{ round.round }}: how far apart they were, {{ round.d.toFixed(2) }} (0 means they all agree).</p>
          <p v-for="(withheld, index) in round.withheld" :key="index" class="text-break">{{ withheld.seat }}'s post was kept from the others: it had {{ withheld.findings.map(findingWords).join(', ') }}.</p>
          <p v-if="round.failed.length" class="text-break">Couldn't answer this round: {{ round.failed.join(', ') }}.</p>
        </div>
        <template v-if="!running">
          <template v-if="detail.summary.status === 'closed'">
            <PanelResult v-if="detail.result" :result="detail.result" />
            <p v-else-if="detail.summary.outcome">{{ outcomeWords(detail.summary.outcome) }}</p>
          </template>
          <p v-if="detail.summary.readOnly" class="text-secondary">{{ OLD_PANEL }}</p>
          <template v-else>
            <div v-if="detail.summary.status === 'paused' && detail.asked" class="mb-3">
              <h3>How long may they take?</h3>
              <template v-for="limit in TIME_LIMITS" :key="limit.label">
                <button v-if="limit.value !== null" type="button" class="btn btn-primary me-2 mb-2" @click="resume(limit.value)">{{ limit.label }}</button>
              </template>
            </div>
            <button v-if="['stopped', 'failed', 'running'].includes(detail.summary.status) || (detail.summary.status === 'paused' && !detail.asked)" type="button" class="btn btn-primary" :disabled="stopping" @click="resume()">Carry on</button>
            <template v-if="detail.summary.status === 'running'">
              <button type="button" class="btn btn-outline-danger ms-2" :disabled="stopping" @click="stopSaved">{{ stopping ? 'Stopping…' : 'Stop for now' }}</button>
              <p class="text-secondary">If this panel is still running somewhere, stop it first, then carry on.</p>
            </template>
            <template v-if="detail.summary.status === 'closed'">
              <h3 class="mt-4">Ask them to reconsider</h3>
              <label for="panel-steer" class="form-label">What should they think about again?</label>
              <textarea id="panel-steer" v-model="steer" class="form-control mb-3" rows="4" />
              <button type="button" class="btn btn-primary" :disabled="!steer.trim()" @click="resume(null, true)">Reconsider</button>
            </template>
          </template>
        </template>
      </template>
      <button type="button" class="btn btn-link" :disabled="running" @click="emit('back')">Back to your panels</button>
    </div>
  </section>
</template>
