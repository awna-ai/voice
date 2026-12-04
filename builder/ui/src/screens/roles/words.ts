import type { Assistant } from '../../types/generated/Assistant'
import type { Role } from '../../types/generated/Role'
import type { RolesCheck } from '../../types/generated/RolesCheck'
import type { RolesProblem } from '../../types/generated/RolesProblem'
import type { Taste } from '../../types/generated/Taste'

export const tasteChangedTail = "taste notes changed since you opened them. Open them again, then save."

export function count(n: number, one: string, many = `${one}s`): string {
  return `${n} ${n === 1 ? one : many}`
}

export function roleName(assistant: Assistant, role: Pick<Role, 'label'>): string {
  return `${assistant.name} · ${role.label}`
}

export function tasteSize(taste: Taste): string {
  const date = new Date(`${taste.changedOn}T00:00:00Z`)
  const changed = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'long', timeZone: 'UTC' }).format(date)
  return `${(taste.bytes / 1024).toFixed(1)} KB, changed ${changed}`
}

export function problemSentence(problem: RolesProblem, roles: Role[]): string {
  const label = (id: string) => roles.find(role => role.id === id)?.label ?? id
  const labels = (ids: string[]) => ids.map(label).join(' and ')
  switch (problem.kind) {
    case 'unownedCategory': return `${problem.category} has no role.`
    case 'categoryOwnedTwice': return `${problem.category} is in ${labels(problem.ids)}.`
    case 'unknownCategory': return `${problem.category} in ${label(problem.id)} is not a kind of decision.`
    case 'skillOwnedTwice': return `${problem.skill} is in ${labels(problem.ids)}.`
    case 'skillOwnedAndShared': return `${problem.skill} is in ${labels(problem.ids)} and is also shared.`
    case 'listedTwice': return `${problem.value} is listed twice in ${label(problem.id)}.`
    case 'unownedSkill': return `${problem.skill} has no role.`
    case 'noSkillsFolder': return `The skills folder ${problem.name}'s roles name is missing. Make that folder again, or ask whoever set it up, then save.`
  }
}

export function checkPassed(assistant: Assistant, check: RolesCheck): string {
  const shared = check.shared > 0 ? ` ${count(check.shared, 'skill belongs', 'skills belong')} to no role, ${check.shared === 1 ? 'with a reason' : 'each with a reason'}.` : ''
  return `Each of ${assistant.name}'s ${count(check.kinds, 'kind')} of decision and ${count(check.skills, 'skill')} has exactly one role.${shared}`
}

export function intro(name: string): string {
  return `Each role is one way of looking at ${name}'s decisions. It owns some kinds of decision and some skills, and keeps your taste for that work. ${name} is still one assistant, and one question can use several roles.`
}

export function noRoles(name: string): string {
  return `${name} has no roles yet. Voice can suggest them from ${name}'s kinds of decision and the skills on this computer, for you to use or change.`
}

export function roleHelp(name: string, label: string, originalLabel?: string): string {
  const previous = originalLabel && originalLabel !== label ? ` It was ${originalLabel}.` : ''
  return `Shown as ${name} · ${label}.${previous} A role is one way of looking at ${name}'s decisions, not another assistant.`
}

export function kindHelp(name: string): string {
  return `When a question is one of these kinds, ${name} answers it through this role.`
}

export function tasteHelp(name: string): string {
  return `What you want ${name} to keep in mind in this role, across all your projects.`
}

export function tasteFileHelp(name: string, id: string): string {
  return `Saved as facets/${id}.md ${tasteFileTail(name)}`
}

export function tasteFileTail(name: string): string {
  return `in ${name}'s folder. Keep it to taste that holds across your projects; a project's own taste stays with that project.`
}

export function suggestionKinds(name: string, n: number): string {
  return `Each of ${name}'s ${count(n, 'kind')} of decision goes to one role.`
}

export function suggestionSkills(n: number): string {
  return `Each of the ${count(n, 'skill')} on this computer goes to the role its name fits.`
}

export function suggestionIntro(name: string, n: number): string {
  return `Voice suggests ${count(n, 'role')} for ${name}. Each role owns some kinds of decision and some skills, and later keeps your taste for that work. ${name} is still one assistant, and one question can use several roles.`
}

export function nextStep(name: string): string {
  return `Next: your permission. You can change ${name}'s roles later, in Roles.`
}

export function compartments(name: string): string {
  return `Voice didn't look in the skills folder, because ${name} keeps compartments.`
}

export function removalKinds(label: string, n: number): string {
  return `${label} owns ${count(n, 'kind')} of decision:`
}

export function removalSkills(n: number): string {
  return `Its ${count(n, 'skill')} ${n === 1 ? 'moves' : 'move'} to the same role:`
}

export const words = {
  skillsHelp: 'This role owns these skills, so your taste for them collects here. Any work can still use any skill.',
  moveSkillHelp: 'A skill another role owns moves here, so it keeps one role.',
  sharedHelp: 'No role owns these skills, so none of their taste collects in one role. Each one says why: some load with a project, some every role uses, some belong to another assistant.',
  shareSkillHelp: 'A skill a role owns leaves that role when you share it.',
  moveKind: 'Choose one. It moves here from its role.',
  addRoleHelp: 'Moving a kind of decision or a skill here takes it out of its old role, so each still has one role.',
  newRoleTaste: 'You can write the taste notes once the role is added.',
  noTaste: 'No taste notes yet.',
  noSkills: 'No skills yet.',
  sharedReason: 'Give every shared skill a reason.',
  tasteStays: 'The taste notes file stays in the folder.',
  historyUnread: 'Voice read none of your history for this. Taste notes start empty; you can write them in Roles at any time.',
  usualRoles: 'Voice started from the usual roles and matched them to the kinds of decision you set up your assistant to learn.',
  unownedHelp: 'Give it a role, or share it with every role and say why.',
  newSkill: 'is new on this computer.',
  rolesReadFailure: "Voice couldn't read these roles. Try again.",
  rolesSaveFailure: "Voice couldn't save these roles. Try again.",
  tasteReadFailure: "Voice couldn't read these taste notes. Try again.",
  tasteShowFailure: "Voice couldn't show the taste notes file. Try again.",
  readingTaste: 'Reading taste notes…',
  noMatchingSkills: 'No matching skills.',
  removalHelp: 'Each one needs a role, so choose where they go.',
  noRemovedTaste: 'This role has no taste notes. Nothing else changes.',
  readingRoles: 'Reading roles…',
  drawingRoles: 'Drawing the roles…',
  nextPermission: 'Next: your permission.',
  savedAs: 'Saved as',
} as const
