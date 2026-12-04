import { expect, it } from 'vitest'
import { assistant, button, screen } from '../../test-support'
import RolesCheck from './RolesCheck.vue'

const pebble = { ...assistant, name: 'Pebble' }
const roles = [{ id: 'designer', label: 'Designer', kinds: ['scope'], skills: ['design-guide'], taste: null }]
const passed = { passed: true, problems: [], kinds: 1, skills: 1, shared: 1, skillsFolder: 'checked' }

it('renders the exact passed check and shared count', () => {
  const wrapper = screen(RolesCheck, undefined, { assistant: pebble, roles, check: passed })
  expect(wrapper.get('[role="status"] .badge').text()).toBe('Check passed')
  expect(wrapper.text()).toContain("Each of Pebble's 1 kind of decision and 1 skill has exactly one role. 1 skill belongs to no role, with a reason.")
  expect(wrapper.find('[role="alert"]').exists()).toBe(false)
})
it('shows unowned skills as code in a warning and opens assignment', async () => {
  const wrapper = screen(RolesCheck, undefined, { assistant: pebble, roles, check: { ...passed, passed: false, problems: [{ kind: 'unownedSkill', skill: 'release-notes' }] } })
  expect(wrapper.get('.alert-warning h3').text()).toBe('1 skill needs a role')
  expect(wrapper.get('.alert-warning code').text()).toBe('release-notes')
  expect(wrapper.text()).toContain('is new on this computer')
  await button(wrapper, 'Give it a role').trigger('click')
  expect(wrapper.emitted('assign')).toEqual([[]])
})
it('lists other check problems as danger sentences', () => {
  const wrapper = screen(RolesCheck, undefined, { assistant: pebble, roles, check: { ...passed, passed: false, problems: [{ kind: 'unownedCategory', category: 'scope' }] } })
  expect(wrapper.get('.alert-danger li').text()).toBe('scope has no role.')
  expect(wrapper.find('[role="status"]').exists()).toBe(false)
})
it('explains the compartment boundary even when the map check passes', () => {
  const wrapper = screen(RolesCheck, undefined, { assistant: pebble, roles, check: { ...passed, skillsFolder: 'notChecked' } })
  expect(wrapper.text()).toContain("Voice didn't look in the skills folder, because Pebble keeps compartments.")
  expect(wrapper.get('.text-secondary').text()).toContain('keeps compartments')
})

const unownedCheck = { ...passed, passed: false, problems: [{ kind: 'unownedSkill', skill: 'release-notes' }, { kind: 'unownedSkill', skill: 'proofread' }] }
it('offers a labelled role choice and both actions for each skill in the editor', async () => {
  const wrapper = screen(RolesCheck, undefined, { assistant: pebble, roles, check: unownedCheck, place: 'editor' })
  expect(wrapper.get('h3').text()).toBe('2 skills need a role')
  expect(wrapper.findAll('.alert-warning p')[0]!.text()).toBe('release-notes is new on this computer. Give it a role, or share it with every role.')
  expect(wrapper.findAll('select')).toHaveLength(2)
  const select = wrapper.get<HTMLSelectElement>('[aria-label="Role for release-notes"]')
  expect(select.element.value).toBe('designer')
  expect(select.classes()).toEqual(expect.arrayContaining(['form-select', 'w-auto']))
  expect(wrapper.get('label').classes()).toContain('visually-hidden')
  await button(wrapper, 'Give it this role').trigger('click')
  expect(wrapper.emitted('move')).toEqual([['release-notes', 'designer']])
  await button(wrapper, 'Share it with every role').trigger('click')
  expect(wrapper.emitted('move')).toEqual([['release-notes', 'designer'], ['release-notes', 'shared']])
})
it('asks for a reason without buttons in the shared panel', () => {
  const wrapper = screen(RolesCheck, undefined, { assistant: pebble, roles, check: unownedCheck, place: 'shared' })
  expect(wrapper.findAll('.alert-warning p')[0]!.text()).toBe('release-notes is new on this computer. Give it a role, or share it with every role and say why.')
  expect(wrapper.findAll('button, select')).toHaveLength(0)
})
