import { defineComponent, h } from 'vue'
import { expect, it, vi } from 'vitest'
import { assistant, deferred, fakeBackend, screen } from '../../test-support'
import type { Backend } from '../../backend'
import type { Roles } from '../../types/generated/Roles'
import type { RoleInput } from '../../types/generated/RoleInput'
import { roleMap } from './test-data'
import { useRolesDraft } from './useRolesDraft'

function draft(value = roleMap(), backend: Backend = fakeBackend()) {
  let state!: ReturnType<typeof useRolesDraft>
  const saved = vi.fn()
  screen(defineComponent({ setup() { state = useRolesDraft({ assistant, roles: value }, saved); return () => h('div') } }), backend)
  return { state, saved }
}

it('recomputes every ownership problem from the current draft instead of trusting a stale check', () => {
  const value = roleMap()
  value.roles[0]!.kinds = ['layout', 'layout', 'mystery']
  value.roles[1]!.kinds = ['layout', 'mystery']
  value.roles[0]!.skills = ['design-guide', 'design-guide', 'planning']
  value.roles[1]!.skills.push('design-guide')
  value.check.problems = [{ kind: 'noSkillsFolder', name: 'Pebble', path: '~/.claude/skills' }]
  const { state } = draft(value)
  expect(state.check.value.passed).toBe(false)
  expect(state.check.value.problems).toEqual(expect.arrayContaining([
    { kind: 'unownedCategory', category: 'scope' },
    { kind: 'categoryOwnedTwice', category: 'layout', ids: ['designer', 'research'] },
    { kind: 'categoryOwnedTwice', category: 'mystery', ids: ['designer', 'research'] },
    { kind: 'unknownCategory', id: 'designer', category: 'mystery' },
    { kind: 'unknownCategory', id: 'research', category: 'mystery' },
    { kind: 'skillOwnedTwice', skill: 'design-guide', ids: ['designer', 'research'] },
    { kind: 'skillOwnedAndShared', skill: 'planning', ids: ['designer'] },
    { kind: 'listedTwice', id: 'designer', field: 'category', value: 'layout' },
    { kind: 'listedTwice', id: 'designer', field: 'skill', value: 'design-guide' },
    { kind: 'unownedSkill', skill: 'release-notes' },
    { kind: 'noSkillsFolder', name: 'Pebble', path: '~/.claude/skills' },
  ]))
  expect(state.check.value.skills).toBe(3)
  state.roles.value = roleMap().roles
  state.moveSkill('release-notes', 'designer')
  expect(state.check.value.problems).toEqual([{ kind: 'noSkillsFolder', name: 'Pebble', path: '~/.claude/skills' }])
})

it('does not invent discovered skills when compartments skip the folder', () => {
  const value = roleMap()
  value.check.skillsFolder = 'notChecked'
  const { state } = draft(value)
  expect(state.check.value).toMatchObject({ passed: true, skillsFolder: 'notChecked', problems: [] })
})

it('keeps invalid destinations unchanged and moves kinds and skills to exactly one owner', () => {
  const { state } = draft()
  state.moveKind('layout', 'missing')
  state.moveSkill('planning', 'missing')
  expect(state.roles.value).toEqual(roleMap().roles)
  expect(state.shared.value).toEqual(roleMap().shared)
  state.moveSkill('planning', 'shared')
  expect(state.shared.value).toEqual(roleMap().shared)
  state.moveKind('scope', 'designer')
  state.moveSkill('research-methods', 'designer')
  state.moveSkill('planning', 'designer')
  expect(state.roles.value[0]).toMatchObject({ kinds: ['layout', 'scope'], skills: ['design-guide', 'research-methods', 'planning'] })
  expect(state.roles.value[1]).toMatchObject({ kinds: [], skills: [] })
  expect(state.shared.value).toEqual([])
  expect(state.changed(state.roles.value[0]!)).toBe(true)
  expect(state.changed(state.roles.value[1]!)).toBe(true)
  expect(roleMap().roles[1]!.kinds).toEqual(['scope'])
})

it('sends the whole immutable draft and exact version and skills folder, keeping edits on refusal', async () => {
  const request = deferred<Roles>()
  const backend = fakeBackend({ saveRoles: vi.fn().mockReturnValue(request.promise) })
  const { state, saved } = draft(roleMap(), backend)
  state.moveKind('scope', 'designer')
  state.moveSkill('research-methods', 'designer')
  const saving = state.save()
  expect(state.locked.value).toBe(true)
  expect(backend.saveRoles).toHaveBeenCalledWith({
    slug: assistant.slug, version: 'loaded-version', skillsDir: '~/.claude/skills',
    roles: [
      { id: 'designer', label: 'Designer', kinds: ['layout', 'scope'], skills: ['design-guide', 'research-methods'] },
      { id: 'research', label: 'Research', kinds: [], skills: [] },
    ], shared: [{ skill: 'planning', reason: 'Every role plans.' }], taste: null,
  })
  state.roles.value[0]!.kinds.push('later')
  expect(vi.mocked(backend.saveRoles).mock.calls[0]![0].roles[0]!.kinds).toEqual(['layout', 'scope'])
  request.reject({ message: 'These roles changed. Look again.' })
  expect(await saving).toBe(false)
  expect(state.error.value).toBe('These roles changed. Look again.')
  expect(state.roles.value[0]!.kinds).toEqual(['layout', 'scope', 'later'])
  expect(saved).not.toHaveBeenCalled()
  expect(state.busy.value).toBe(false)
})

it('clones explicit add-role inputs and taste before calling the backend', async () => {
  const pending = deferred<Roles>()
  const backend = fakeBackend({ saveRoles: vi.fn().mockReturnValue(pending.promise) })
  const { state } = draft(roleMap(), backend)
  const inputs: RoleInput[] = [{ id: null, label: 'Builder', kinds: ['layout', 'scope'], skills: ['design-guide', 'research-methods'] }]
  const taste = { id: 'designer', text: 'Keep the key decision first.', version: 'taste-version' }
  const saving = state.save(taste, inputs)
  inputs[0]!.kinds.push('later')
  taste.text = 'Changed later.'
  expect(vi.mocked(backend.saveRoles).mock.calls[0]![0]).toMatchObject({
    roles: [{ kinds: ['layout', 'scope'] }], taste: { text: 'Keep the key decision first.', version: 'taste-version' },
  })
  pending.resolve(roleMap())
  expect(await saving).toBe(true)
})

it('blocks moves and saves for a read-only map, and requires a shared reason', async () => {
  const backend = fakeBackend()
  const { state } = draft({ ...roleMap(), editable: false }, backend)
  state.moveKind('scope', 'designer')
  state.moveSkill('research-methods', 'designer')
  expect(state.roles.value).toEqual(roleMap().roles)
  expect(await state.save()).toBe(false)
  expect(backend.saveRoles).not.toHaveBeenCalled()
  const editable = draft(roleMap(), backend).state
  editable.moveSkill('design-guide', 'shared')
  expect(await editable.save()).toBe(false)
  expect(editable.error.value).toBe('Give every shared skill a reason.')
  expect(backend.saveRoles).not.toHaveBeenCalled()
})
