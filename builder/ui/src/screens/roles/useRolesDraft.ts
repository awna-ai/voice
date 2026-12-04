import { computed, ref, watch } from 'vue'
import { useBackend } from '../../backend'
import { failureMessage } from '../../failure'
import type { Assistant } from '../../types/generated/Assistant'
import type { Roles } from '../../types/generated/Roles'
import type { Role } from '../../types/generated/Role'
import type { RoleInput } from '../../types/generated/RoleInput'
import type { TasteInput } from '../../types/generated/TasteInput'
import { words } from './words'

export function useRolesDraft(props: { assistant: Assistant; roles: Roles }, saved: (value: Roles) => void) {
  const backend = useBackend()
  const baseline = ref(props.roles)
  const roles = ref<Role[]>([])
  const shared = ref<Roles['shared']>([])
  const busy = ref(false)
  const error = ref('')
  function reset(value: Roles) {
    baseline.value = value
    roles.value = value.roles.map(role => ({ ...role, kinds: [...role.kinds], skills: [...role.skills] }))
    shared.value = value.shared.map(skill => ({ ...skill }))
  }
  watch(() => props.roles, reset, { immediate: true })
  const locked = computed(() => busy.value || !baseline.value.editable)
  function changed(role: Role) {
    return JSON.stringify(role) !== JSON.stringify(baseline.value.roles.find(item => item.id === role.id))
  }
  function moveKind(kind: string, target: string) {
    const recipient = roles.value.find(role => role.id === target)
    if (locked.value || !recipient) return
    for (const role of roles.value) {
      role.kinds = role === recipient ? [...new Set(role.kinds)] : role.kinds.filter(value => value !== kind)
    }
    if (!recipient.kinds.includes(kind)) recipient.kinds.push(kind)
  }
  function moveSkill(skill: string, target: string) {
    const recipient = roles.value.find(role => role.id === target)
    if (locked.value || (target !== 'shared' && !recipient)) return
    for (const role of roles.value) {
      role.skills = role === recipient ? [...new Set(role.skills)] : role.skills.filter(value => value !== skill)
    }
    const previous = shared.value.find(value => value.skill === skill)
    shared.value = shared.value.filter(value => value.skill !== skill)
    if (target === 'shared') shared.value.push(previous ?? { skill, reason: '' })
    else if (recipient && !recipient.skills.includes(skill)) recipient.skills.push(skill)
  }
  const check = computed(() => {
    const current = baseline.value
    const problems: Roles['check']['problems'] = []
    const kinds = new Map<string, string[]>()
    const ownedSkills = new Map<string, string[]>()
    const known = new Set(current.kinds)
    for (const role of roles.value) {
      for (const [field, values, owners] of [
        ['category', role.kinds, kinds],
        ['skill', role.skills, ownedSkills],
      ] as const) {
        const seen = new Set<string>()
        const repeated = new Set<string>()
        for (const value of values) {
          if (seen.has(value)) repeated.add(value)
          else owners.set(value, [...(owners.get(value) ?? []), role.id])
          seen.add(value)
        }
        for (const value of repeated) problems.push({ kind: 'listedTwice', id: role.id, field, value })
      }
      for (const category of new Set(role.kinds)) {
        if (!known.has(category)) problems.push({ kind: 'unknownCategory', id: role.id, category })
      }
    }
    for (const kind of current.kinds) {
      if (!kinds.has(kind)) problems.push({ kind: 'unownedCategory', category: kind })
    }
    for (const [category, ids] of kinds) {
      if (ids.length > 1) problems.push({ kind: 'categoryOwnedTwice', category, ids: [...ids].sort() })
    }
    for (const [skill, ids] of ownedSkills) {
      if (ids.length > 1) problems.push({ kind: 'skillOwnedTwice', skill, ids: [...ids].sort() })
      if (shared.value.some(item => item.skill === skill)) problems.push({ kind: 'skillOwnedAndShared', skill, ids: [...ids].sort() })
    }
    const skills = new Set([...current.roles.flatMap(role => role.skills), ...current.shared.map(item => item.skill), ...(current.check.skillsFolder === 'checked' ? current.skillsOnComputer : [])])
    for (const skill of skills) {
      if (!ownedSkills.has(skill) && !shared.value.some(item => item.skill === skill)) problems.push({ kind: 'unownedSkill', skill })
    }
    for (const problem of current.check.problems) {
      if (problem.kind === 'noSkillsFolder') problems.push(problem)
    }
    return { ...current.check, passed: problems.length === 0, problems, kinds: kinds.size, skills: ownedSkills.size, shared: shared.value.length }
  })
  async function save(taste: TasteInput | null = null, inputs?: RoleInput[]) {
    if (locked.value) return false
    error.value = ''
    if (shared.value.some(item => !item.reason.trim())) {
      error.value = words.sharedReason
      return false
    }
    busy.value = true
    try {
      const value = await backend.saveRoles({
        slug: props.assistant.slug, version: baseline.value.version, skillsDir: baseline.value.skillsDir,
        roles: (inputs ?? roles.value).map(({ id, label, kinds, skills }) => ({ id, label, kinds: [...kinds], skills: [...skills] })),
        shared: shared.value.map(item => ({ ...item })), taste: taste ? { ...taste } : null,
      })
      reset(value)
      saved(value)
      return true
    } catch (failure) {
      error.value = failureMessage(failure, words.rolesSaveFailure)
      return false
    } finally {
      busy.value = false
    }
  }
  return { baseline, roles, shared, check, busy, error, locked, changed, moveKind, moveSkill, save }
}
