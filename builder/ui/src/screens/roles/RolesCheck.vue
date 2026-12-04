<script setup lang="ts">
import { computed, ref, useId } from 'vue'
import type { Assistant } from '../../types/generated/Assistant'
import type { Role } from '../../types/generated/Role'
import type { RolesCheck } from '../../types/generated/RolesCheck'
import { checkPassed, compartments, count, problemSentence, roleName } from './words'

const props = withDefaults(defineProps<{ assistant: Assistant; roles: Role[]; check: RolesCheck; place?: 'home' | 'editor' | 'shared'; disabled?: boolean }>(), { place: 'home', disabled: false })
const emit = defineEmits<{ assign: []; move: [skill: string, target: string] }>()
const choices = ref<Record<string, string>>({})
const id = useId()
const unowned = computed(() => props.check.problems.filter(problem => problem.kind === 'unownedSkill'))
const otherProblems = computed(() => props.check.problems.filter(problem => problem.kind !== 'unownedSkill'))
</script>

<template>
  <div>
    <div v-if="check.passed" class="d-flex flex-wrap align-items-center gap-2" role="status">
      <span class="badge bg-success-subtle text-success-emphasis">Check passed</span>
      <span>{{ checkPassed(assistant, check) }}</span>
    </div>
    <div v-if="unowned.length" class="alert alert-warning mb-0" role="alert">
      <div>
        <h3 class="alert-title">{{ count(unowned.length, 'skill needs', 'skills need') }} a role</h3>
        <div v-for="(problem, index) in unowned" :key="problem.skill">
          <p :class="place === 'shared' ? 'mb-0' : 'mb-2'"><code>{{ problem.skill }}</code> {{ place === 'home' ? `is new on this computer, and none of ${assistant.name}'s roles owns it yet.` : place === 'editor' ? 'is new on this computer. Give it a role, or share it with every role.' : 'is new on this computer. Give it a role, or share it with every role and say why.' }}</p>
          <div v-if="place === 'editor'" class="d-flex flex-wrap gap-2">
            <label :for="`${id}-${index}`" class="visually-hidden">Role for {{ problem.skill }}</label>
            <select :id="`${id}-${index}`" class="form-select w-auto" :aria-label="`Role for ${problem.skill}`" :value="choices[problem.skill] ?? roles[0]?.id" :disabled="disabled" @change="choices[problem.skill] = ($event.target as HTMLSelectElement).value">
              <option v-for="role in roles" :key="role.id" :value="role.id">{{ roleName(assistant, role) }}</option>
            </select>
            <button type="button" class="btn btn-warning" :disabled="disabled || !roles.length" @click="emit('move', problem.skill, choices[problem.skill] ?? roles[0]!.id)">Give it this role</button>
            <button type="button" class="btn btn-outline-secondary" :disabled="disabled" @click="emit('move', problem.skill, 'shared')">Share it with every role</button>
          </div>
        </div>
        <button v-if="place === 'home'" type="button" class="btn btn-warning" :disabled="disabled" @click="emit('assign')">Give it a role</button>
      </div>
    </div>
    <div v-if="otherProblems.length" class="alert alert-danger" role="alert">
      <ul class="mb-0"><li v-for="(problem, index) in otherProblems" :key="index">{{ problemSentence(problem, roles) }}</li></ul>
    </div>
    <p v-if="check.skillsFolder === 'notChecked'" class="text-secondary small mt-2 mb-0">{{ compartments(assistant.name) }}</p>
  </div>
</template>
