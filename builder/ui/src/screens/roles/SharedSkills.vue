<script setup lang="ts">
import { computed, ref } from 'vue'
import type { Assistant } from '../../types/generated/Assistant'
import type { Role } from '../../types/generated/Role'
import type { SharedSkill } from '../../types/generated/SharedSkill'
import SkillSearch from './SkillSearch.vue'
import { roleName, words } from './words'
const props = defineProps<{ assistant: Assistant; roles: Role[]; shared: SharedSkill[]; originalShared?: SharedSkill[]; skills: string[]; disabled: boolean }>()
const emit = defineEmits<{ move: [skill: string, target: string]; reason: [skill: string, reason: string]; save: [] }>()
const moving = ref('')
const unowned = computed(() => props.skills.filter(skill => !props.roles.some(role => role.skills.includes(skill)) && !props.shared.some(item => item.skill === skill)))
function giveRole(skill: string, event: Event) { const target = (event.target as HTMLSelectElement).value; if (target) emit('move', skill, target); moving.value = '' }
</script>
<template>
  <div class="border rounded p-4">
    <h3 class="mb-1">Shared skills</h3>
    <p class="text-secondary small mb-3">{{ words.sharedHelp }}</p>
    <div class="table-responsive border rounded mb-4">
      <table class="table table-sm table-vcenter card-table mb-0">
        <thead><tr><th>Skill</th><th>Why it's shared</th><th></th></tr></thead>
        <tbody>
          <tr v-for="item in [...shared, ...unowned.map(skill => ({ skill, reason: '' }))]" :key="item.skill">
            <td><code>{{ item.skill }}</code> <span v-if="unowned.includes(item.skill)" class="badge bg-warning-subtle text-warning-emphasis">New on this computer</span></td>
            <td><template v-if="(originalShared ?? shared).some(saved => saved.skill === item.skill && saved.reason.trim())">{{ item.reason }}</template><input v-else type="text" class="form-control form-control-sm" :aria-label="`Why ${item.skill} is shared`" placeholder="Why it's shared" :value="item.reason" :disabled="disabled" @input="emit('reason', item.skill, ($event.target as HTMLInputElement).value)"></td>
            <td class="text-end"><button type="button" class="btn btn-sm btn-outline-secondary" :disabled="disabled" @click="moving = moving === item.skill ? '' : item.skill">Give it a role…</button><select v-if="moving === item.skill" class="form-select form-select-sm mt-2" :aria-label="`Role for ${item.skill}`" :disabled="disabled" @change="giveRole(item.skill, $event)"><option value="">Choose a role</option><option v-for="role in roles" :key="role.id" :value="role.id">{{ roleName(assistant, role) }}</option></select></td>
          </tr>
        </tbody>
      </table>
    </div>
    <label for="share-skill" class="form-label">Share another skill</label>
    <SkillSearch id="share-skill" label="Share another skill" :roles="roles" :shared="shared" :skills="skills" current="shared" :disabled="disabled" @select="emit('move', $event, 'shared')" />
    <div class="form-hint">{{ words.shareSkillHelp }}</div>
    <div class="d-flex flex-wrap gap-2 border-top pt-3 mt-4"><button type="button" class="btn btn-primary" :disabled="disabled" @click="emit('save')">Save shared skills</button></div>
  </div>
</template>
