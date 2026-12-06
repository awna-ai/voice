<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useBackend } from '../../backend'
import { failureMessage } from '../../failure'
import type { HeldSummary } from '../../types/generated/HeldSummary'
import type { HeldDetail } from '../../types/generated/HeldDetail'
import type { Approved } from '../../types/generated/Approved'

const props = defineProps<{ item: HeldSummary, busy: boolean }>()
const emit = defineEmits<{ changed: [message: string, failed: boolean], running: [value: boolean] }>()
const backend = useBackend()
const detail = ref<HeldDetail | null>(null)
const loaded = computed(() => detail.value?.summary.room === props.item.room && detail.value?.summary.seq === props.item.seq)
const confirming = ref(false)
watch(() => [props.item.room, props.item.seq], () => {
  detail.value = null
  confirming.value = false
})
const pending = ref(false)
let gone = false
onBeforeUnmount(() => {
  gone = true
  if (pending.value) emit('running', false)
})
const error = ref('')
const actions = { 'pr.review': 'Review of', 'pr.summarize': 'Summary of', 'ci.explain': 'Checks explained for' }
const outcomes: Record<Approved['outcome'], string> = {
  posted: 'Posted.',
  expired: 'It expired, so Flight dropped it.',
  closed: 'The pull request is closed, so nothing was posted. It stays here until you decline it.',
  headMoved: 'The pull request changed since this was written, so nothing was posted. Decline it, or ask for a new review.',
}
async function request(operation: 'open' | 'approve' | 'decline') {
  if (pending.value || props.busy || (operation === 'approve' && !loaded.value)) return
  pending.value = true
  emit('running', true)
  error.value = ''
  const key = { room: props.item.room, seq: props.item.seq }
  try {
    if (operation === 'open') {
      detail.value = null
      confirming.value = false
      const answer = await backend.flightsHeldItem(key)
      if (answer.summary.room === key.room && answer.summary.seq === key.seq) detail.value = answer
    } else if (operation === 'approve') {
      const answer = await backend.flightsApprove(key)
      confirming.value = false
      emit('changed', outcomes[answer.outcome] + (answer.link ? `\n${answer.link}` : ''), false)
    } else {
      await backend.flightsDecline(key)
      confirming.value = false
      emit('changed', 'Declined. Nothing was posted.', false)
    }
  } catch (failure) {
    const sentence = failureMessage(failure, "Flight couldn't do that. Try again; if it fails again, please report it.")
    if (operation === 'open') error.value = sentence
    else emit('changed', sentence, true)
  } finally {
    pending.value = false
    if (!gone) emit('running', false)
  }
}
</script>

<template>
  <li class="mb-4 text-break" data-held-row>
    <h4>{{ actions[item.action as keyof typeof actions] }} {{ item.repo }} #{{ item.pr }}</h4>
    <p>{{ item.flight }}</p>
    <p style="white-space: pre-wrap">{{ item.summary }}</p>
    <p>{{ item.comments }} line comments · Expires {{ new Date(item.expiresAt * 1000).toLocaleString() }}</p>
    <p v-if="item.headMoved" class="text-secondary">The pull request changed since this was written</p>
    <p v-if="error" class="alert alert-danger" role="alert">{{ error }}</p>
    <div v-if="detail" class="mt-3">
      <p v-if="detail.body !== null" style="white-space: pre-wrap">{{ detail.body }}</p>
      <div v-for="(comment, index) in detail.lineComments" :key="index" class="mb-3">
        <p class="mb-1">{{ comment.path }}:{{ comment.line }}</p>
        <p style="white-space: pre-wrap">{{ comment.body }}</p>
      </div>
    </div>
    <p v-if="confirming">{{ item.action === 'pr.review' ? 'This posts the review on GitHub under your name.' : 'This posts the reply in the room.' }}</p>
    <div class="d-flex gap-2 flex-wrap">
      <button type="button" class="btn btn-outline-secondary" :disabled="pending || busy" @click="request('open')">Open</button>
      <template v-if="confirming">
        <button type="button" class="btn btn-primary" :disabled="pending || busy" @click="request('approve')">{{ item.action === 'pr.review' ? 'Post it to GitHub' : 'Post it to the room' }}</button>
        <button type="button" class="btn btn-outline-secondary" :disabled="pending || busy" @click="confirming = false">Cancel</button>
      </template>
      <button v-else type="button" class="btn btn-primary" :disabled="pending || busy || !loaded" @click="confirming = true">Approve</button>
      <button type="button" class="btn btn-outline-secondary" :disabled="pending || busy" @click="request('decline')">Decline</button>
    </div>
    <p v-if="!loaded" class="text-secondary mt-2">Open it first to read what would be posted.</p>
  </li>
</template>
