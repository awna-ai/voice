<script setup lang="ts">
import { computed, onUnmounted, ref } from 'vue'
import { useBackend } from '../backend'
import { failureMessage } from '../failure'
import type { Assistant } from '../types/generated/Assistant'
import type { SpendingLimit } from '../types/generated/SpendingLimit'
import ProviderChoice from './connect/ProviderChoice.vue'
import type { ProviderSetting } from '../types/generated/ProviderSetting'
import type { ClaudeStatus } from '../types/generated/ClaudeStatus'

const props = defineProps<{ assistant: Assistant }>()
const emit = defineEmits<{ next: [] }>()
const backend = useBackend()
const provider = ref<ProviderSetting>()
const providerLoaded = ref(false)
let claudeStarted = false
function showProvider(answer: ProviderSetting) {
  provider.value = answer
  providerReady()
}
function providerReady() {
  providerLoaded.value = true
  if (provider.value?.chosen !== 'self-hosted' && provider.value?.chosen !== 'command' && provider.value?.chosen !== 'hosted' && !claudeStarted) {
    claudeStarted = true
    void check()
    void loadLimit()
  }
}
const status = ref<ClaudeStatus>()
const loading = ref(true)
const signingIn = ref(false)
const key = ref('')
const savingKey = ref(false)
const signingOut = ref(false)
const signOutError = ref('')
const signOutMessage = ref('')
async function check() {
  key.value = ''
  loading.value = true
  signOutError.value = ''
  signOutMessage.value = ''
  status.value = undefined
  try {
    status.value = await backend.claudeCheck()
  } catch (failure) {
    status.value = {
      ready: false,
      subscription: false,
      message: failureMessage(failure, "Voice couldn't check Claude Code. Close it and open it again."),
      note: null,
      canSignIn: false,
      canSignInWithSubscription: false,
      consoleTakesKey: false,
    }
  } finally {
    loading.value = false
  }
}
async function signIn(subscription: boolean) {
  key.value = ''
  signingIn.value = true
  signOutError.value = ''
  signOutMessage.value = ''
  try {
    status.value = await backend.claudeSignIn({ subscription })
  } catch (failure) {
    status.value = {
      ready: false,
      subscription: false,
      message: failureMessage(failure, "Voice couldn't start signing in to Claude. Close it and open it again."),
      note: null,
      canSignIn: true,
      canSignInWithSubscription: false,
      consoleTakesKey: false,
    }
  } finally {
    signingIn.value = false
  }
}
async function saveKey() {
  if (savingKey.value || !key.value.trim()) return
  savingKey.value = true
  signOutError.value = ''
  signOutMessage.value = ''
  const apiKey = key.value.trim()
  key.value = ''
  try {
    status.value = await backend.claudeSaveKey({ apiKey })
  } catch (failure) {
    status.value = {
      ready: false,
      subscription: false,
      message: failureMessage(failure, "Voice couldn't keep your key. Close it and open it again."),
      note: null,
      canSignIn: true,
      canSignInWithSubscription: false,
      consoleTakesKey: true,
    }
  } finally {
    savingKey.value = false
  }
}
async function signOut() {
  if (signingOut.value) return
  signingOut.value = true
  signOutError.value = ''
  signOutMessage.value = ''
  try {
    status.value = await backend.claudeSignOut()
    signOutMessage.value = status.value.note ?? ''
  } catch (failure) {
    signOutError.value = failureMessage(failure, "Voice couldn't sign out of Claude Code. Try again.")
  } finally {
    signingOut.value = false
  }
}
async function cancelSignIn() {
  try {
    await backend.claudeSignInCancel()
  } catch {
    // The pending sign-in still ends even if cancelling fails.
  }
}
onUnmounted(() => {
  key.value = ''
  if (signingIn.value) void cancelSignIn()
})
const limit = ref<SpendingLimit>()
const day = ref('')
const step = ref('')
const loadingLimit = ref(true)
const savingLimit = ref(false)
const limitError = ref('')
const savedMessage = ref('')
const limitSaveFailure = "Voice couldn't save the limit. Check there's space on this computer, then try again."
const limitLoadFailure = "Voice couldn't read the limit. Close it and open it again."
const amountProblem = 'Enter an amount like 50.00, or 0 for no limit.'
const dayProblem = computed(() => {
  const amount = dollars(day.value)
  if (amount === undefined) return amountProblem
  return amount > 1000 ? 'The daily limit can be at most $1,000. Enter 0 for no limit.' : ''
})
const stepProblem = computed(() => {
  const amount = dollars(step.value)
  if (amount === undefined) return amountProblem
  if (amount > 1000) return 'One step can use at most $1,000. Enter 0 for no limit.'
  const daily = dollars(day.value)
  return daily !== undefined && daily > 0 && amount > 0 && amount > daily
    ? "One step can't use more than the daily limit." : ''
})

function showLimit(answer: SpendingLimit) {
  limit.value = answer
  day.value = answer.dailyUsd.toFixed(2)
  step.value = answer.callUsd.toFixed(2)
}
async function loadLimit() {
  try {
    showLimit(await backend.spendingLimit({ slug: props.assistant.slug }))
  } catch (failure) {
    limitError.value = failureMessage(failure, limitLoadFailure)
  } finally {
    loadingLimit.value = false
  }
}
function dollars(value: string): number | undefined {
  const amount = value.trim().replace(/^\$/, '')
  const parsed = Number(amount)
  return /^\d+(\.\d{1,2})?$/.test(amount) && Number.isFinite(parsed) ? parsed : undefined
}
async function saveLimit() {
  if (loadingLimit.value || savingLimit.value || !!dayProblem.value || !!stepProblem.value) return
  limitError.value = ''
  savedMessage.value = ''
  const dailyUsd = dollars(day.value)
  const callUsd = dollars(step.value)
  if (dailyUsd === undefined || callUsd === undefined) return
  savingLimit.value = true
  try {
    const answer = await backend.setSpendingLimit({ slug: props.assistant.slug, dailyUsd, callUsd })
    showLimit(answer)
    savedMessage.value = answer.dailyUsd === 0
      ? answer.callUsd === 0
        ? "Saved. There's no limit."
        : `Saved. There's no daily limit, and one step may use at most $${answer.callUsd.toFixed(2)}.`
      : answer.callUsd === 0
        ? `Saved. Voice stops for the day at about $${answer.dailyUsd.toFixed(2)}, with no separate limit for one step.`
        : `Saved. Voice stops for the day at about $${answer.dailyUsd.toFixed(2)}, and one step may use at most $${answer.callUsd.toFixed(2)}.`
  } catch (failure) {
    limitError.value = failureMessage(failure, limitSaveFailure)
  } finally {
    savingLimit.value = false
  }
}
</script>

<template>
  <ProviderChoice :assistant="assistant" :busy="signingIn" @unavailable="providerReady" @loaded="showProvider" @changed="showProvider" />
  <section v-if="provider?.chosen === 'self-hosted' || provider?.chosen === 'command' || provider?.chosen === 'hosted'" class="card mt-3">
    <div class="card-body p-5">
      <p v-if="provider?.chosen === 'command'">Your own command does this assistant's model steps, so there's nothing to sign in to here.</p>
      <p v-else-if="provider?.chosen === 'hosted'">Your hosted AI service does this assistant's model steps, so there's nothing to sign in to here.</p>
      <p v-else>Your model server runs on your own machines, so there's nothing to sign in to and nothing to pay.</p>
      <button type="button" class="btn btn-primary" @click="emit('next')">Next: your history</button>
    </div>
  </section>
  <template v-else-if="providerLoaded">
  <section class="card mt-3">
    <div class="card-body p-5">
      <h2 class="mb-3">Connect Claude</h2>
      <p v-if="status?.ready && status.subscription">Voice works through your own Claude Code, signed in with your own Claude subscription, so what it does uses your plan.</p>
      <p v-else>Voice works through your own Claude Code, signed in with your own Anthropic Console account, which is billed for what it uses. It checks that now, and you set how much it may use in a day.</p>
      <div v-if="loading" class="spinner-border" role="status"><span class="visually-hidden">Checking Claude Code…</span></div>
      <template v-else-if="signingIn">
        <div class="mb-3" role="status"><span class="spinner-border spinner-border-sm me-2" aria-hidden="true"></span>Finish signing in on the page that opened in your browser. Voice carries on when you're done.</div>
        <button type="button" class="btn btn-outline-secondary" @click="cancelSignIn">Cancel</button>
      </template>
      <template v-else-if="status">
        <div class="alert" :class="status.ready ? 'alert-success' : 'alert-warning'" role="alert">{{ status.message }}</div>
        <p v-if="status.ready && status.note" class="text-secondary">{{ status.note }}</p>
        <div v-if="signOutError" class="alert alert-danger" role="alert">{{ signOutError }}</div>
        <p v-if="signOutMessage" role="status">{{ signOutMessage }}</p>
        <template v-if="status.ready">
          <button type="button" class="btn btn-primary" :disabled="signingOut" @click="emit('next')">Next: your history</button>
          <button type="button" class="btn btn-outline-secondary ms-2" :disabled="signingOut" @click="signOut">Sign out</button>
        </template>
        <template v-if="!status.ready">
          <template v-if="status.canSignIn && status.consoleTakesKey">
            <div v-if="savingKey" class="mb-3" role="status"><span class="spinner-border spinner-border-sm me-2" aria-hidden="true"></span>Checking your key with Claude Code…</div>
            <form v-else class="mb-3" @submit.prevent="saveKey">
              <label for="console-key" class="form-label">Anthropic Console API key</label>
              <input id="console-key" v-model="key" type="password" class="form-control" autocomplete="off" autocapitalize="off" spellcheck="false" aria-describedby="console-key-help" :disabled="savingKey" />
              <div id="console-key-help" class="form-text">Make a key at console.anthropic.com, under API keys. Voice keeps it in this computer's password store and gives it only to Claude Code. What Claude Code does with it is billed to your Console account.</div>
              <button type="submit" class="btn btn-primary mt-3" :disabled="savingKey || !key.trim()">Save the key</button>
            </form>
          </template>
          <button v-else-if="status.canSignIn" type="button" class="btn btn-primary" @click="signIn(false)">Sign in with Anthropic Console</button>
          <button v-if="status.canSignInWithSubscription" type="button" class="btn btn-outline-secondary ms-2" @click="signIn(true)">Sign in with a Claude subscription (testers)</button>
          <button type="button" :class="status.canSignIn ? 'btn btn-outline-secondary ms-2' : 'btn btn-primary'" @click="check">Check again</button>
        </template>
      </template>
      <p v-if="status?.consoleTakesKey" class="text-secondary mt-3 mb-0">Voice never sees your password. It keeps your Anthropic Console API key in this computer's password store and gives it only to Claude Code. Its sign-in is separate from the Claude app and from the Claude Code you use yourself.</p>
      <p v-else class="text-secondary mt-3 mb-0">Voice never sees your password: you sign in on Anthropic's own page. Its sign-in is separate from the Claude app and from the Claude Code you use yourself.</p>
    </div>
  </section>
  <section class="card mt-3">
    <div class="card-body p-5">
      <h2 class="mb-3">How much it may use</h2>
      <p v-if="status?.ready && status.subscription">Signed in with your Claude subscription, Voice has no daily limit: it stops for the day when Claude Code says your plan is nearly used up, and leaves the rest for you. The daily limit is for an Anthropic Console sign-in only.</p>
      <template v-else>
        <p>The amounts are Claude Code's own estimates.</p>
        <div v-if="limitError" class="alert alert-danger" role="alert">{{ limitError }}</div>
        <template v-if="limit && status && !loading && !signingIn">
          <div class="row g-3">
            <div class="col-md-6">
              <label for="limit-day" class="form-label">Stop for the day at about</label>
              <div class="input-group">
                <span class="input-group-text">$</span>
                <input id="limit-day" v-model="day" class="form-control" :class="{ 'is-invalid': !!dayProblem }" :aria-invalid="!!dayProblem" aria-describedby="limit-day-problem" inputmode="decimal" :disabled="loadingLimit || savingLimit" />
                <div id="limit-day-problem" class="invalid-feedback">{{ dayProblem }}</div>
              </div>
            </div>
            <div class="col-md-6">
              <label for="limit-step" class="form-label">Most one step may use</label>
              <div class="input-group">
                <span class="input-group-text">$</span>
                <input id="limit-step" v-model="step" class="form-control" :class="{ 'is-invalid': !!stepProblem }" :aria-invalid="!!stepProblem" aria-describedby="limit-step-problem" inputmode="decimal" :disabled="loadingLimit || savingLimit" />
                <div id="limit-step-problem" class="invalid-feedback">{{ stepProblem }}</div>
              </div>
            </div>
          </div>
          <p class="mt-3">Enter 0 in either box for no limit. With no limit for one step, the day's last step may go a little over.</p>
          <p class="mt-3">If the build reaches the limit, it carries on tomorrow. Voice checks the limit before every step, so it stops before it goes over.</p>
          <button type="button" class="btn btn-primary" :disabled="loadingLimit || savingLimit || !!dayProblem || !!stepProblem" @click="saveLimit">Save the limit</button>
          <p v-if="savedMessage" class="mt-3 mb-0" role="status">{{ savedMessage }}</p>
        </template>
      </template>
    </div>
  </section>
  </template>
</template>
