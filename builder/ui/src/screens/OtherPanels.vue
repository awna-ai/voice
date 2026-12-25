<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue'
import { useBackend } from '../backend'
import { failureMessage } from '../failure'
import type { Assistant } from '../types/generated/Assistant'
import type { OtherPanels } from '../types/generated/OtherPanels'

const props = defineProps<{ assistant: Assistant }>()
const backend = useBackend()
const setting = ref<OtherPanels>()
const switchOn = ref(false)
const switchField = ref<HTMLInputElement>()
const noticeVisible = computed(() => setting.value && !setting.value.on && !setting.value.chosen && setting.value.askedWhileOff > 0)
const dailyTurns = ref<number | string>(20)
const numberEdited = ref(false)
const saving = ref(false)
const error = ref('')
let readNumber = 0
let mounted = true
let timer: number | undefined

function show(answer: OtherPanels) {
  setting.value = answer
  switchOn.value = answer.on
  if (!numberEdited.value) dailyTurns.value = answer.dailyTurns
}
async function read() {
  if (saving.value) return
  const currentRead = ++readNumber
  try {
    const answer = await backend.otherPanels({ slug: props.assistant.slug })
    if (!mounted || currentRead !== readNumber) return
    show(answer)
    error.value = ''
  } catch (failure) {
    if (!mounted || currentRead !== readNumber) return
    error.value = failureMessage(failure, "Voice couldn't read this setting. Try again.")
  }
}
function onFocus() {
  void read()
}
onMounted(() => {
  void read()
  window.addEventListener('focus', onFocus)
  timer = window.setInterval(onFocus, 5000)
})
onUnmounted(() => {
  mounted = false
  readNumber++
  window.removeEventListener('focus', onFocus)
  window.clearInterval(timer)
})
function validNumber() {
  return typeof dailyTurns.value === 'number' && Number.isInteger(dailyTurns.value)
    && dailyTurns.value >= 1 && dailyTurns.value <= 1000
}
function turns(count: number) {
  return `${count} ${count === 1 ? 'turn' : 'turns'}`
}
async function save(on: boolean, number: number, savingNumber = false) {
  if (saving.value || !setting.value) return
  saving.value = true
  readNumber++
  error.value = ''
  try {
    const answer = await backend.setOtherPanels({ slug: props.assistant.slug, on, dailyTurns: number })
    if (!mounted) return
    if (savingNumber) numberEdited.value = false
    show(answer)
  } catch (failure) {
    if (!mounted) return
    switchOn.value = setting.value.on
    error.value = failureMessage(failure, "Voice couldn't save your choice. Try again.")
  } finally {
    saving.value = false
  }
}
async function choose(on: boolean, fromNotice = false) {
  if (!setting.value) return
  await save(on, setting.value.dailyTurns)
  if (fromNotice && !noticeVisible.value) {
    await nextTick()
    switchField.value?.focus()
  }
}
function saveNumber() {
  if (!setting.value || !validNumber() || typeof dailyTurns.value !== 'number') return
  void save(setting.value.on, dailyTurns.value, true)
}
</script>

<template>
  <section class="mb-3">
    <h3 class="h4">Other apps' panels</h3>
    <div class="form-check form-switch">
      <input ref="switchField" :id="`other-panels-${assistant.slug}`" v-model="switchOn" type="checkbox" class="form-check-input" :disabled="!setting || saving" :aria-describedby="`other-panels-help-${assistant.slug}`" @change="choose(switchOn)">
      <label :for="`other-panels-${assistant.slug}`" class="form-check-label">Answer in other apps' panels</label>
    </div>
    <p :id="`other-panels-help-${assistant.slug}`" class="text-secondary">Other apps on this computer can ask {{ assistant.name }} to answer in their panels. Each answer uses your own Claude plan.</p>
    <div v-if="setting?.on" class="mb-3">
      <label :for="`other-panels-turns-${assistant.slug}`" class="form-label">Most turns a day</label>
      <div class="row g-2 align-items-start">
        <div class="col-auto">
          <input :id="`other-panels-turns-${assistant.slug}`" v-model="dailyTurns" class="form-control" :class="{ 'is-invalid': !validNumber() }" type="number" min="1" max="1000" step="1" :disabled="saving" :aria-invalid="!validNumber()" :aria-describedby="!validNumber() ? `other-panels-invalid-${assistant.slug}` : undefined" @input="numberEdited = true">
          <div v-if="!validNumber()" :id="`other-panels-invalid-${assistant.slug}`" class="invalid-feedback">Choose a whole number from 1 to 1,000.</div>
        </div>
        <div class="col-auto"><button type="button" class="btn btn-primary" :disabled="saving || !validNumber()" @click="saveNumber">Save</button></div>
      </div>
    </div>
    <div aria-live="polite">
      <template v-if="setting">
        <div v-if="noticeVisible" class="alert alert-info" role="note">
          <p>Another app asked {{ assistant.name }} to answer in a panel. {{ assistant.name }} answers there only if you turn this on.</p>
          <div class="btn-list">
            <button type="button" class="btn btn-primary" :disabled="saving" @click="choose(true, true)">Turn it on</button>
            <button type="button" class="btn btn-secondary" :disabled="saving" @click="choose(false, true)">Keep it off</button>
          </div>
        </div>
        <p v-if="setting.answering">{{ assistant.name }} is answering in another app's panel now.</p>
        <p v-if="!setting.problem && (setting.on || setting.turnsToday > 0)">{{ setting.turnsToday }} of {{ setting.dailyTurns }} turns used today.</p>
        <p v-if="!setting.problem && setting.on && setting.turnsToday >= setting.dailyTurns">{{ assistant.name }} has used today's {{ setting.dailyTurns }} turns, so it stays silent in other apps' panels until tomorrow.</p>
        <p v-if="!setting.problem && setting.turnsToday === 0 && setting.lastDay">Last turn: {{ setting.lastDay }}.</p>
        <p v-if="setting.missedAtLimit > 0">Since Voice was opened, {{ assistant.name }} missed {{ turns(setting.missedAtLimit) }} because that day's turns were used up.</p>
        <p v-if="setting.missed > 0">Since Voice was opened, {{ assistant.name }} missed {{ turns(setting.missed) }} for another reason. The last one: {{ setting.lastMissed }}</p>
        <p v-if="!setting.on && setting.chosen && setting.askedWhileOff > 0">Since Voice was opened, other apps asked {{ assistant.name }} for {{ turns(setting.askedWhileOff) }} while this was off.</p>
      </template>
    </div>
    <div v-if="setting?.problem" class="alert alert-warning" role="alert">{{ setting.problem }}</div>
    <div v-if="error" class="alert alert-danger" role="alert">{{ error }}</div>
  </section>
</template>
