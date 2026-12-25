<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { useBackend } from '../backend'
import { failureMessage } from '../failure'
import type { PracticeRoundView } from '../types/generated/PracticeRoundView'
import type { PracticeOption } from '../types/generated/PracticeOption'
import type { Assistant } from '../types/generated/Assistant'
import type { WaitingClosed } from '../types/generated/WaitingClosed'
import type { WaitingChangeView } from '../types/generated/WaitingChangeView'
import OtherPanels from './OtherPanels.vue'
import ChangePoints from './review/ChangePoints.vue'
import Badge from './roles/Badge.vue'
import RolesTable from './roles/RolesTable.vue'
import RolesCheck from './roles/RolesCheck.vue'
import { noRoles, words } from './roles/words'
import type { Roles } from '../types/generated/Roles'

const emit = defineEmits<{ open: [assistant: Assistant]; roles: [assistant: Assistant]; suggest: [assistant: Assistant]; make: []; rooms: [] }>()
const backend = useBackend()
const assistants = ref<Assistant[]>([])
const loading = ref(true)
const error = ref('')
const folderErrors = ref<Record<string, string>>({})
const roleMaps = ref<Record<string, Roles>>({})
const roleErrors = ref<Record<string, string>>({})
const readingRoles = ref<Record<string, boolean>>({})
async function readRoles(assistant: Assistant) {
  readingRoles.value[assistant.slug] = true
  delete roleErrors.value[assistant.slug]
  try {
    roleMaps.value[assistant.slug] = await backend.roles({ slug: assistant.slug })
  } catch (failure) {
    roleErrors.value[assistant.slug] = failureMessage(failure, words.rolesReadFailure)
  } finally {
    readingRoles.value[assistant.slug] = false
  }
}
const keepsRunningInBackground = ref(false)
const waiting = ref<Record<string, {
  view: WaitingChangeView
  shownId: string | null
  line: string
  lineClass: string
  error: string
  busy: boolean
  read: number
}>>({})

type PracticeChoice = 'skip' | 'words' | PracticeOption['letter']
type PracticeState = {
  view: PracticeRoundView
  shownKey: string | null
  choices: Record<number, { choice: PracticeChoice; words: string }>
  line: string
  lineClass: string
  error: string
  busy: boolean
  read: number
}
const practice = ref<Record<string, PracticeState>>({})
async function readPracticeFor(assistant: Assistant, clearError = true) {
  const state = practice.value[assistant.slug]!
  if (state.busy) return
  const read = ++state.read
  try {
    const view = await backend.practiceRound({ slug: assistant.slug })
    if (state.busy || state.read !== read) return
    state.view = view
    if (clearError) state.error = ''
    const shownKey = view.round ? JSON.stringify([view.round.id, view.round.questions.map(q => [q.n, q.question])]) : null
    if (view.round && shownKey !== state.shownKey) {
      state.shownKey = shownKey
      state.choices = Object.fromEntries(view.round.questions.map(q => [q.n, { choice: 'skip', words: '' }]))
      state.line = ''
    } else if (!view.round && !view.refused && state.shownKey && !state.line) {
      state.line = 'These practice questions were answered somewhere else.'
      state.lineClass = 'text-secondary'
    }
  } catch (failure) {
    if (state.busy || state.read !== read) return
    if (clearError || !state.error) {
      state.error = failureMessage(failure, "Your assistant's kept answers can't be read, so nothing was changed. Use the voice command to see what's wrong.")
    }
  }
}
async function readPractice() {
  await Promise.allSettled(assistants.value.map(assistant => readPracticeFor(assistant)))
}
function hasPracticeAnswer(state: PracticeState) {
  return state.view.round?.questions.some(q => {
    const answer = state.choices[q.n]!
    return answer.choice !== 'skip' && (answer.choice !== 'words' || answer.words.trim() !== '')
  }) ?? false
}
async function answerPractice(assistant: Assistant) {
  const state = practice.value[assistant.slug]!
  if (state.busy || !state.view.round || !hasPracticeAnswer(state)) return
  state.busy = true
  state.read++
  state.error = ''
  const questions = [...state.view.round.questions].sort((a, b) => a.n - b.n)
  const picks = questions.flatMap(q => {
    const { choice } = state.choices[q.n]!
    return choice !== 'skip' && choice !== 'words' ? [{ n: q.n, letter: choice }] : []
  })
  const words = questions.flatMap(q => {
    const answer = state.choices[q.n]!
    const text = answer.words.trim()
    return answer.choice === 'words' && text ? [{ n: q.n, text }] : []
  })
  try {
    const result = await backend.answerPracticeRound({ slug: assistant.slug, round: state.view.round.id, picks, words })
    state.line = result.line
    state.lineClass = result.refused === 0 ? 'text-success' : 'text-warning'
  } catch (failure) {
    state.error = failureMessage(failure, "Voice couldn't save your answers. Try again.")
  } finally {
    state.busy = false
  }
  await Promise.allSettled([readPracticeFor(assistant, false)])
}

function decisionLine(name: string, closed: WaitingClosed) {
  const { decision, next } = closed
  const lineClass = decision === 'approved' ? 'alert alert-success' : 'alert alert-info'
  switch (decision) {
    case 'approved':
      switch (next?.kind) {
        case 'testsHere':
          return { lineClass, line: next.saves
            ? `Approved. Within five minutes Voice tests the change on all your answers, keeps it only if nothing gets worse, and saves ${name}.`
            : next.savePage
              ? `Approved. Within five minutes Voice tests the change on all your answers and keeps it only if nothing gets worse. Then open ${name}'s Save page to save it.`
              : `Approved. Within five minutes Voice tests the change on all your answers and keeps it only if nothing gets worse. ${name} isn't saved anywhere yet, so a kept change stays in ${name}'s folder on this computer.` }
        case 'testOnReview':
        case undefined:
          break
        default: {
          const unhandled: never = next
          return unhandled
        }
      }
      return { lineClass, line: `Approved. Open ${name} and test the change on Review to put it to use.` }
    case 'declined':
      return { lineClass, line: 'Declined. Nothing changed; your answers stay saved for the next change.' }
    case 'superseded':
      return { lineClass, line: `${name}'s decisions changed since this change was drafted, so it no longer applies. Your answers stay saved for the next change.` }
    default: {
      const unhandled: never = decision
      return unhandled
    }
  }
}
async function readWaitingFor(assistant: Assistant, clearError = true) {
  const state = waiting.value[assistant.slug]!
  if (state.busy) return
  const read = ++state.read
  const view = await backend.waitingChange({ slug: assistant.slug })
  if (state.busy || state.read !== read) return
  state.view = view
  if (clearError) state.error = ''
  if (view.change) {
    state.shownId = view.change.id
    state.line = ''
  } else if (state.shownId && !state.line && !view.refused && view.closed?.id === state.shownId) {
    if (view.closed.decision === 'superseded' || !view.closed.elsewhere) {
      Object.assign(state, decisionLine(assistant.name, view.closed))
    } else {
      state.line = `The change to ${assistant.name} was answered elsewhere.`
      state.lineClass = 'text-secondary'
    }
  }
}
async function readWaiting() {
  await Promise.allSettled(assistants.value.map(assistant => readWaitingFor(assistant)))
}
function onFocus() {
  void readWaiting()
  void readPractice()
}
onMounted(() => window.addEventListener('focus', onFocus))
onUnmounted(() => window.removeEventListener('focus', onFocus))

async function answer(assistant: Assistant, approve: boolean) {
  const state = waiting.value[assistant.slug]!
  if (state.busy || !state.view.change) return
  state.busy = true
  state.read++
  state.error = ''
  try {
    const view = await backend.answerWaitingChange({ slug: assistant.slug, id: state.view.change.id, approve })
    state.view = view
    if (view.closed) {
      Object.assign(state, decisionLine(assistant.name, view.closed))
    }
  } catch (failure) {
    state.error = failureMessage(failure, "Voice couldn't save your answer. Try again.")
  } finally {
    state.busy = false
  }
  if (state.error) await Promise.allSettled([readWaitingFor(assistant, false)])
}

onMounted(async () => {
  try {
    keepsRunningInBackground.value = (await backend.appInfo()).keepsRunningInBackground
  } catch {
    // The standing hint stays hidden when app info is unavailable.
  }
})
onMounted(async () => {
  try {
    assistants.value = await backend.listAssistants()
    for (const assistant of assistants.value) {
      waiting.value[assistant.slug] = {
        view: { change: null, closed: null, refused: null }, shownId: null,
        line: '', lineClass: '', error: '', busy: false, read: 0,
      }
    }
    for (const assistant of assistants.value) {
      practice.value[assistant.slug] = {
        view: { round: null, refused: null }, shownKey: null, choices: {},
        line: '', lineClass: '', error: '', busy: false, read: 0,
      }
    }
    void readWaiting()
    void readPractice()
    void Promise.allSettled(assistants.value.map(readRoles))
  } catch (failure) {
    error.value = failureMessage(failure, "Voice couldn't look for your assistants. Close it and open it again.")
  } finally {
    loading.value = false
  }
})
async function showFolder(assistant: Assistant) {
  delete folderErrors.value[assistant.slug]
  try {
    await backend.showAssistantFolder({ slug: assistant.slug })
  } catch (failure) {
    folderErrors.value[assistant.slug] = failureMessage(failure, "Voice couldn't open the folder.")
  }
}
</script>

<template>
  <section class="card mt-4">
    <div class="card-body p-5">
      <h2 class="mb-4">Your assistants</h2>
      <div v-if="keepsRunningInBackground" class="alert alert-info" role="note">Voice keeps your assistants available after you close its window. To stop it, right-click Voice in the Dock and choose <strong>Stop Running in Background</strong>.</div>
      <div v-if="loading" class="spinner-border" role="status">
        <span class="visually-hidden">Looking for your assistants…</span>
      </div>
      <div v-else-if="error" class="alert alert-danger" role="alert">{{ error }}</div>
      <template v-else>
        <p v-if="assistants.length === 0">You haven't made an assistant yet.</p>
        <div v-else class="list-group mb-4">
          <div v-for="assistant in assistants" :key="assistant.slug" class="list-group-item">
            <strong>{{ assistant.name }}</strong>
            <p class="mb-1">Learns from {{ assistant.principal }}</p>
            <p class="text-secondary">{{ assistant.consent.agreed ? 'Permission given' : 'Needs your permission' }}</p>
            <div v-if="readingRoles[assistant.slug]" class="text-secondary small mb-3" role="status">Reading roles…</div>
            <template v-else-if="roleErrors[assistant.slug]">
              <div class="alert alert-danger small" role="alert">{{ roleErrors[assistant.slug] }}</div>
              <button type="button" class="btn btn-sm btn-outline-secondary mb-3" @click="readRoles(assistant)">Try again</button>
            </template>
            <div v-else-if="roleMaps[assistant.slug]?.hasMap" class="mb-3">
              <h3 class="h4 mb-2">Roles<Badge kind="new" /></h3>
              <RolesTable :assistant="assistant" :roles="roleMaps[assistant.slug]!.roles" />
              <div class="mt-2"><RolesCheck :assistant="assistant" :roles="roleMaps[assistant.slug]!.roles" :check="roleMaps[assistant.slug]!.check" @assign="emit('roles', assistant)" /></div>
            </div>
            <p v-else-if="roleMaps[assistant.slug]">{{ noRoles(assistant.name) }}</p>
            <OtherPanels v-if="assistant.consent.agreed" :assistant="assistant" />
            <div v-if="waiting[assistant.slug] && (waiting[assistant.slug]!.view.change || waiting[assistant.slug]!.view.refused || waiting[assistant.slug]!.line || waiting[assistant.slug]!.error)" class="mb-3" aria-live="polite">
              <div v-if="waiting[assistant.slug]!.view.refused" class="alert alert-warning small" role="alert">{{ waiting[assistant.slug]!.view.refused }}</div>
              <p v-else-if="waiting[assistant.slug]!.line" :class="waiting[assistant.slug]!.lineClass">{{ waiting[assistant.slug]!.line }}</p>
              <template v-else-if="waiting[assistant.slug]!.view.change">
                <p><strong>A change to {{ assistant.name }} waits for you</strong></p>
                <p>{{ waiting[assistant.slug]!.view.change!.summary }}</p>
                <details class="mb-3">
                  <summary>See the change</summary>
                  <ChangePoints :points="waiting[assistant.slug]!.view.change!.points" />
                </details>
                <div class="btn-list">
                  <button type="button" class="btn btn-primary" :disabled="waiting[assistant.slug]!.busy" @click="answer(assistant, true)">Approve</button>
                  <button type="button" class="btn btn-secondary" :disabled="waiting[assistant.slug]!.busy" @click="answer(assistant, false)">Decline</button>
                </div>
                <p class="text-secondary mt-2 mb-0">Approve: {{ assistant.name }} changes only after the change is tested on all your answers and nothing gets worse. Decline: nothing changes, and your answers stay saved for the next change.</p>
              </template>
              <div v-if="waiting[assistant.slug]!.error" class="alert alert-danger small mt-2" role="alert">{{ waiting[assistant.slug]!.error }}</div>
            </div>
            <div v-if="practice[assistant.slug] && (practice[assistant.slug]!.view.round || practice[assistant.slug]!.view.refused || practice[assistant.slug]!.line || practice[assistant.slug]!.error)" class="mb-3" aria-live="polite">
              <div v-if="practice[assistant.slug]!.view.refused" class="alert alert-warning small" role="alert">{{ practice[assistant.slug]!.view.refused }}</div>
              <p v-else-if="practice[assistant.slug]!.line" :class="practice[assistant.slug]!.lineClass">{{ practice[assistant.slug]!.line }}</p>
              <template v-else-if="practice[assistant.slug]!.view.round">
                <p><strong>{{ assistant.name }} has practice questions for you</strong></p>
                <p class="text-secondary">Drafted {{ practice[assistant.slug]!.view.round!.drafted.slice(0, 10) }}. Answer the ones you want and leave the rest. Each answer becomes a test that {{ assistant.name }}'s changes must pass.</p>
                <fieldset v-for="question in practice[assistant.slug]!.view.round!.questions" :key="question.n" class="mb-3" :disabled="practice[assistant.slug]!.busy">
                  <legend class="form-label">{{ question.n }}. {{ question.question }}</legend>
                  <label class="form-check">
                    <input v-model="practice[assistant.slug]!.choices[question.n]!.choice" class="form-check-input" type="radio" :name="`practice-${assistant.slug}-${question.n}`" value="skip">
                    <span class="form-check-label">Skip this question</span>
                  </label>
                  <label v-for="option in question.options" :key="option.letter" class="form-check">
                    <input v-model="practice[assistant.slug]!.choices[question.n]!.choice" class="form-check-input" type="radio" :name="`practice-${assistant.slug}-${question.n}`" :value="option.letter">
                    <span class="form-check-label"><strong>{{ option.label }}</strong> <span v-if="option.description" class="text-secondary">{{ option.description }}</span></span>
                  </label>
                  <label class="form-check">
                    <input v-model="practice[assistant.slug]!.choices[question.n]!.choice" class="form-check-input" type="radio" :name="`practice-${assistant.slug}-${question.n}`" value="words">
                    <span class="form-check-label">Answer in my own words</span>
                  </label>
                  <template v-if="practice[assistant.slug]!.choices[question.n]!.choice === 'words'">
                    <label class="visually-hidden" :for="`practice-${assistant.slug}-${question.n}-words`">Your own words for question {{ question.n }}</label>
                    <textarea :id="`practice-${assistant.slug}-${question.n}-words`" v-model="practice[assistant.slug]!.choices[question.n]!.words" class="form-control mt-2" rows="3" maxlength="2000"></textarea>
                  </template>
                </fieldset>
                <button type="button" class="btn btn-primary" :disabled="practice[assistant.slug]!.busy || !hasPracticeAnswer(practice[assistant.slug]!)" @click="answerPractice(assistant)">Save my answers</button>
                <p class="text-secondary mt-2 mb-0">Only you answer these. {{ assistant.name }} never answers its own practice questions.</p>
              </template>
              <div v-if="practice[assistant.slug]!.error" class="alert alert-danger small mt-2" role="alert">{{ practice[assistant.slug]!.error }}</div>
            </div>
            <div class="btn-list">
              <button type="button" class="btn btn-outline-primary" @click="emit('open', assistant)">Open</button>
              <button v-if="roleMaps[assistant.slug]?.hasMap" type="button" class="btn btn-outline-primary" @click="emit('roles', assistant)">Roles<Badge kind="new" /></button>
              <button v-if="roleMaps[assistant.slug] && !roleMaps[assistant.slug]!.hasMap" type="button" class="btn btn-primary" @click="emit('suggest', assistant)">Suggest roles</button>
              <button type="button" class="btn btn-outline-secondary" @click="emit('rooms')">Open rooms</button>
              <button type="button" class="btn btn-outline-secondary" @click="showFolder(assistant)">Show the folder</button>
            </div>
            <div v-if="folderErrors[assistant.slug]" class="alert alert-danger small mt-3 mb-0" role="alert">{{ folderErrors[assistant.slug] }}</div>
          </div>
        </div>
      </template>
      <button type="button" class="btn btn-primary mt-3" @click="emit('make')">Make a new one</button>
    </div>
  </section>
</template>
