<script setup lang="ts">
import { ref, watch } from 'vue'
import Welcome from './screens/Welcome.vue'
import Assistants from './screens/Assistants.vue'
import NewAssistant from './screens/NewAssistant.vue'
import Consent from './screens/Consent.vue'
import ConnectClaude from './screens/ConnectClaude.vue'
import Save from './screens/Save.vue'
import OtherComputers from './screens/OtherComputers.vue'
import Sources from './screens/Sources.vue'
import TurnOn from './screens/TurnOn.vue'
import ClaudeAiFiles from './screens/ClaudeAiFiles.vue'
import Skills from './screens/Skills.vue'
import Permissions from './screens/Permissions.vue'
import Forget from './screens/Forget.vue'
import Build from './screens/Build.vue'
import Report from './screens/Report.vue'
import Review from './screens/Review.vue'
import Panels from './screens/Panels.vue'
import Radio from './screens/Radio.vue'
import Flights from './screens/Flights.vue'
import Ask from './screens/Ask.vue'
import Roles from './screens/Roles.vue'
import SuggestRoles from './screens/SuggestRoles.vue'
import Badge from './screens/roles/Badge.vue'
import type { Assistant } from './types/generated/Assistant'
import type { Consent as ConsentAnswer } from './types/generated/Consent'
import type { Roles as RoleMap } from './types/generated/Roles'
import { steps } from './steps'

const view = ref<'home' | 'new' | 'roles' | 'consent' | 'connect' | 'sources' | 'save' | 'build' | 'report' | 'review' | 'panels' | 'ask' | 'flights' | 'radio'>('home')
const suggestingRoles = ref(false)
const rolesBeforePermission = ref(false)
const savedRoles = ref<RoleMap>()
const buildOpened = ref(false)
const buildRunning = ref(false)
const panelsRunning = ref(false)
const flightsRunning = ref(false)
const askRunning = ref(false)
const openingRunning = ref(false)
const reviewOpened = ref(false)
const reviewRunning = ref(false)
watch(view, value => {
  if (value === 'review') reviewOpened.value = true
})
const resets = ref(0)
function forgotten() {
  if (!assistant.value) return
  assistant.value = { ...assistant.value, consent: { agreed: false, agreedOn: null } }
  buildOpened.value = false
  reviewOpened.value = false
  reviewRunning.value = false
  buildRunning.value = false
  resets.value += 1
}
const assistant = ref<Assistant | null>(null)
function open(chosen: Assistant) {
  if (panelsRunning.value || flightsRunning.value || askRunning.value) return
  buildOpened.value = false
  reviewOpened.value = false
  reviewRunning.value = false
  assistant.value = chosen
  savedRoles.value = undefined
  view.value = chosen.consent.agreed ? 'connect' : 'consent'
}
function made(chosen: Assistant) {
  buildOpened.value = false
  reviewOpened.value = false
  reviewRunning.value = false
  assistant.value = chosen
  savedRoles.value = undefined
  view.value = 'consent'
}
function openRoles(chosen: Assistant, suggest = false, next = false) {
  if (buildRunning.value || reviewRunning.value || panelsRunning.value || flightsRunning.value || askRunning.value || openingRunning.value) return
  assistant.value = chosen
  savedRoles.value = undefined
  suggestingRoles.value = suggest
  rolesBeforePermission.value = next
  view.value = 'roles'
}
function created(chosen: Assistant) {
  made(chosen)
  openRoles(chosen, true, true)
}
function usedRoles(roles: RoleMap) {
  savedRoles.value = roles
  suggestingRoles.value = false
  if (rolesBeforePermission.value) {
    rolesBeforePermission.value = false
    view.value = 'consent'
  }
}
function agreed(consent: ConsentAnswer) {
  if (!assistant.value) return
  assistant.value = { ...assistant.value, consent }
  if (consent.agreed) view.value = 'connect'
}
function goToStep(step: string) {
  if (!assistant.value || panelsRunning.value || flightsRunning.value || askRunning.value || openingRunning.value) return
  if (step === 'roles' && view.value === 'roles') return
  if (step !== 'roles') savedRoles.value = undefined
  if (step === 'roles') {
    if (buildRunning.value || reviewRunning.value) return
    suggestingRoles.value = false
    rolesBeforePermission.value = false
    view.value = 'roles'
  }
  if (step === 'consent') view.value = 'consent'
  if (step === 'save') view.value = 'save'
  if ((step === 'connect' || step === 'sources' || step === 'build' || step === 'report' || step === 'review') && assistant.value.consent.agreed) {
    view.value = step
    if (step === 'build') buildOpened.value = true
  }
}
function disabled(step: string) {
  if (step === 'roles') return !assistant.value || buildRunning.value || reviewRunning.value || panelsRunning.value || flightsRunning.value || askRunning.value || openingRunning.value
  if (step === 'consent' || step === 'save') return !assistant.value
  return !assistant.value?.consent.agreed
}
function home() {
  if (flightsRunning.value) return
  askRunning.value = false
  openingRunning.value = false
  panelsRunning.value = false
  buildOpened.value = false
  reviewOpened.value = false
  reviewRunning.value = false
  buildRunning.value = false
  assistant.value = null
  savedRoles.value = undefined
  view.value = 'home'
}
</script>

<template>
  <div class="page">
    <div class="page-body">
      <div class="container-xl">
        <div class="row g-5">
          <aside v-if="view !== 'radio'" class="col-3">
            <h2 v-if="assistant" class="h4 mb-4">Making {{ assistant.name }}</h2>
            <ol class="ps-3 mb-0">
              <li v-for="step in steps" :key="step.id" :aria-disabled="disabled(step.id) ? 'true' : undefined" class="mb-4 ps-1">
                <button v-if="assistant" type="button"
                  class="btn btn-link p-0 text-start text-reset" :disabled="disabled(step.id)"
                  :aria-disabled="disabled(step.id) ? 'true' : undefined" :aria-current="view === step.id ? 'step' : undefined"
                  @click="goToStep(step.id)">
                  <span data-step-title>{{ step.title }}</span>
                  <Badge v-if="step.id === 'roles'" kind="new" />
                </button>
                <span v-else class="d-block"><span data-step-title>{{ step.title }}</span><Badge v-if="step.id === 'roles'" kind="new" /></span>
                <span v-if="disabled(step.id)" class="d-block text-secondary small">{{
                  assistant ? 'Needs your permission first' : 'Choose an assistant first'
                }}</span>
              </li>
            </ol>
          </aside>
          <main :class="view === 'radio' ? 'col-12' : 'col-9'">
            <div v-if="view !== 'home'" class="mb-4"><button type="button" class="btn btn-link p-0" :disabled="buildRunning || reviewRunning || panelsRunning || flightsRunning || askRunning || openingRunning" @click="home">Your assistants</button>
            <Badge kind="changed" /></div>
            <p v-if="openingRunning" class="text-secondary">Wait for Voice to finish opening it before you leave.</p>
            <p v-if="flightsRunning" class="text-secondary">Wait for Flight to answer before you leave.</p>
            <p v-if="askRunning" class="text-secondary">Wait for the answer before you leave.</p>
            <p v-if="panelsRunning" class="text-secondary">Stop the panel first to leave Panels.</p>
            <p v-if="reviewRunning" class="text-secondary">Wait for the test to finish to choose another assistant.</p>
            <p v-if="buildRunning" class="text-secondary">Stop the build first to choose another assistant.</p>
            <template v-if="view === 'home'">
              <Welcome />
              <Assistants @open="open" @roles="openRoles($event)" @suggest="openRoles($event, true)" @make="view = 'new'" @rooms="view = 'radio'" />
              <section class="card mt-4">
                <div class="card-body">
                  <h2 class="card-title">Ask one assistant</h2>
                  <p>Ask one of your assistants a question and see how it would answer, with only what you choose.</p>
                  <button type="button" class="btn btn-primary" @click="view = 'ask'">Ask an assistant</button>
                </div>
              </section>
              <div class="row row-cards mt-2">
                <div class="col-12 col-md-6">
                  <section class="card">
                    <div class="card-body">
                      <h2 class="card-title">Panels</h2>
                      <p>Ask several of your assistants one question. They work it out in rounds and come back with a joint answer, with any disagreement in full.</p>
                      <button type="button" class="btn btn-primary" @click="view = 'panels'">Ask a panel</button>
                    </div>
                  </section>
                </div>
                <div class="col-12 col-md-6">
                  <section class="card">
                    <div class="card-body">
                      <h2 class="card-title">Radio</h2>
                      <p>See every room your assistants are in, read along, and write to them when you need to.</p>
                      <button type="button" class="btn btn-primary" @click="view = 'radio'">Open Radio</button>
                    </div>
                  </section>
                </div>
              </div>
              <section class="card mt-4">
                <div class="card-body">
                  <h2 class="card-title">Flights</h2>
                  <p>See what Flight is doing on this computer, approve the work it holds for you, and read its log.</p>
                  <button type="button" class="btn btn-primary" @click="view = 'flights'">Open Flights</button>
                </div>
              </section>
            </template>
            <Radio v-else-if="view === 'radio'" />
            <Flights v-else-if="view === 'flights'" @running="flightsRunning = $event" />
            <Ask v-else-if="view === 'ask'" @running="askRunning = $event" />
            <Panels v-else-if="view === 'panels'" @running="panelsRunning = $event" />
            <NewAssistant v-else-if="view === 'new'" @created="created" @made="made" @cancel="home" @running="openingRunning = $event" />
            <template v-else-if="view === 'roles' && assistant">
              <SuggestRoles v-if="suggestingRoles" :key="assistant.slug" :assistant="assistant" :next="rolesBeforePermission" @used="usedRoles" />
              <Roles v-else :key="assistant.slug" :assistant="assistant" :loaded="savedRoles" />
            </template>
            <Consent v-else-if="view === 'consent' && assistant" :key="assistant.slug" :assistant="assistant" @agreed="agreed" @next="goToStep('connect')" />
            <ConnectClaude v-else-if="view === 'connect' && assistant" :key="assistant.slug" :assistant="assistant" @next="goToStep('sources')" />
            <Sources v-else-if="view === 'sources' && assistant" :key="assistant.slug" :assistant="assistant" @next="goToStep('build')" />
            <Report v-else-if="view === 'report' && assistant" :assistant="assistant" @build="goToStep('build')" @next="goToStep('review')" />
            <template v-else-if="view === 'save' && assistant">
              <Save :key="`save-${assistant.slug}-${resets}`" :assistant="assistant" @updated="assistant = $event" />
              <OtherComputers :key="`computers-${assistant.slug}-${resets}`" :assistant="assistant" />
              <TurnOn :key="`on-${assistant.slug}-${resets}`" :assistant="assistant" />
              <ClaudeAiFiles :key="`files-${assistant.slug}-${resets}`" :assistant="assistant" />
              <Skills :key="`skills-${assistant.slug}-${resets}`" :assistant="assistant" />
              <Permissions :key="`permissions-${assistant.slug}-${resets}`" :assistant="assistant" />
              <Forget :key="`forget-${assistant.slug}`" :assistant="assistant" @forgotten="forgotten" />
            </template>
            <Build v-if="buildOpened && assistant" v-show="view === 'build'" :key="assistant.slug" :assistant="assistant" @running="buildRunning = $event" @report="goToStep('report')" />
            <Review v-if="reviewOpened && assistant" v-show="view === 'review'" :active="view === 'review'" :key="assistant.slug" :assistant="assistant" @running="reviewRunning = $event" />
          </main>
        </div>
      </div>
    </div>
  </div>
</template>
