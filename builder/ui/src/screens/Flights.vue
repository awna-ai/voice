<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useBackend } from '../backend'
import { failureMessage } from '../failure'
import type { FlightsStatus } from '../types/generated/FlightsStatus'
import type { FlightRun } from '../types/generated/FlightRun'
import type { HeldSummary } from '../types/generated/HeldSummary'
import HeldRow from './flights/HeldRow.vue'

const emit = defineEmits<{ running: [value: boolean] }>()
const activeRequests = ref(0)
watch(activeRequests, value => emit('running', value > 0), { flush: 'sync' })
function running(value: boolean) { activeRequests.value += value ? 1 : -1 }
const backend = useBackend()
const status = ref<FlightsStatus | null>(null)
const held = ref<HeldSummary[]>([])
const runs = ref<FlightRun[]>([])
const loading = ref(false)
const error = ref('')
const notice = ref('')
const problem = ref('')
const absent = "Flight isn't running on this computer."
const fallback = "Flight didn't answer. Try again in a moment."
const newest = computed(() => [...runs.value].sort((a, b) => b.started - a.started || b.seq - a.seq))
const words = { started: 'Running', done: 'Done', refused: 'Refused by your command', failed: 'Failed' }
const badges = { started: 'bg-warning-subtle text-warning-emphasis', done: 'bg-success-subtle text-success-emphasis', refused: 'bg-secondary-subtle text-secondary-emphasis', failed: 'bg-danger-subtle text-danger-emphasis' }
const localTime = (seconds: number) => new Date(seconds * 1000).toLocaleString()
async function readStatusAndHeld() {
  const [now, waiting] = await Promise.all([backend.flightsStatus(), backend.flightsHeld()])
  status.value = now
  held.value = waiting
}
async function refresh() {
  if (loading.value || activeRequests.value > 0) return
  loading.value = true
  error.value = ''
  notice.value = ''
  problem.value = ''
  try {
    const [now, waiting, log] = await Promise.all([backend.flightsStatus(), backend.flightsHeld(), backend.flightsRuns()])
    status.value = now
    held.value = waiting
    runs.value = log
  } catch (failure) {
    error.value = failureMessage(failure, fallback)
    status.value = null
  } finally { loading.value = false }
}
async function changed(message: string, failed: boolean) {
  problem.value = failed ? message : ''
  notice.value = failed ? '' : message
  running(true)
  try { await readStatusAndHeld() }
  catch (failure) {
    error.value = failureMessage(failure, fallback)
    status.value = null
    held.value = []
  } finally { running(false) }
}
onMounted(refresh)
</script>

<template>
  <section v-if="error === absent" class="card">
    <div class="card-body"><p role="status">{{ absent }}</p><button type="button" class="btn btn-outline-secondary" :disabled="loading || activeRequests > 0" @click="refresh">Refresh</button></div>
  </section>
  <div v-else>
    <div class="d-flex align-items-center justify-content-between mb-3">
      <h2 class="mb-0">Flights</h2>
      <button type="button" class="btn btn-outline-secondary" :disabled="loading || activeRequests > 0" @click="refresh">Refresh</button>
    </div>
    <p v-if="loading" role="status">Reading Flight…</p>
    <p v-if="error" class="alert alert-danger" role="alert">{{ error }}</p>
    <p v-if="problem" class="alert alert-danger" role="alert">{{ problem }}</p>
    <p v-if="notice" class="alert alert-info text-break" role="status" style="white-space: pre-wrap">{{ notice }}</p>
    <template v-if="status">
      <section class="card mb-4"><div class="card-body">
        <h3 class="card-title">Now</h3>
        <p v-if="status.running" class="text-break">Working on a request in {{ status.running.flight }}.</p>
        <p v-else>Flight is waiting for requests.</p>
        <p class="mb-0">{{ status.waiting }} waiting · {{ status.held }} held for you</p>
      </div></section>
      <section class="card mb-4"><div class="card-body">
        <h3 class="card-title">Held for you</h3>
        <p v-if="!held.length">Nothing is waiting for your approval.</p>
        <ul v-else class="list-unstyled mb-0">
          <HeldRow v-for="item in held" :key="JSON.stringify([item.room, item.seq])" :item="item" :busy="loading || activeRequests > 0" @changed="changed" @running="running" />
        </ul>
      </div></section>
      <section class="card"><div class="card-body">
        <h3 class="card-title">Log</h3>
        <p v-if="!runs.length">No runs yet.</p>
        <ul v-else class="list-unstyled mb-0">
          <li v-for="run in newest" :key="JSON.stringify([run.room, run.seq])" class="mb-3 text-break">
            <p class="mb-1">{{ run.flight }} · {{ run.room }}</p>
            <p class="mb-1">{{ localTime(run.started) }} – {{ run.ended === null ? 'still running' : localTime(run.ended) }}</p>
            <p class="mb-1"><span class="badge" :class="badges[run.status as keyof typeof badges]">{{ words[run.status as keyof typeof words] }}</span></p>
            <p v-if="run.reason" style="white-space: pre-wrap">{{ run.reason }}</p>
          </li>
        </ul>
      </div></section>
    </template>
  </div>
</template>
