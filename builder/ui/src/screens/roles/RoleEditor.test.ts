import { flushPromises } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { assistant, button, fakeBackend, screen } from '../../test-support'
import RoleEditor from './RoleEditor.vue'
import { roleMap } from './test-data'

it('names the original owner of a moved kind after it leaves that role', () => {
  const original = roleMap()
  const roles = roleMap().roles
  roles[0]!.kinds.push('scope'); roles[1]!.kinds = []
  const wrapper = screen(RoleEditor, undefined, { assistant, role: roles[0], roles, originalRoles: original.roles, original: original.roles[0], shared: [], skills: [], changed: true, disabled: false })
  expect(wrapper.text()).toContain('moves here from Research')
  expect(wrapper.text()).toContain('Not saved yet')
})

it('disables every field and action when editing is unavailable', () => {
  const map = roleMap()
  const wrapper = screen(RoleEditor, undefined, { assistant, role: map.roles[0], roles: map.roles, originalRoles: map.roles, shared: map.shared, skills: map.skillsOnComputer, changed: false, disabled: true })
  expect(wrapper.findAll('input,select,textarea,button').every(control => control.attributes('disabled') !== undefined)).toBe(true)
})

it('shows the previous name after a rename and marks the taste help path as a file', async () => {
  const map = roleMap()
  const wrapper = screen(RoleEditor, fakeBackend(), { assistant, role: { ...map.roles[0]!, label: 'Writer' }, roles: map.roles, original: map.roles[0], originalRoles: map.roles, shared: map.shared, skills: map.skillsOnComputer, changed: true, disabled: false })
  expect(wrapper.text()).toContain('It was Designer.')
  await button(wrapper, 'Edit taste notes').trigger('click'); await flushPromises()
  expect(wrapper.get('#taste-help-designer code').text()).toBe('facets/designer.md')
})

it('loads taste on demand and clears its changed badge after a successful save replaces the baseline', async () => {
  const map = roleMap()
  const backend = fakeBackend({ readTaste: vi.fn().mockResolvedValue({ text: 'Keep it clear.', version: 'taste-version' }) })
  const wrapper = screen(RoleEditor, backend, { assistant, role: map.roles[0], roles: map.roles, original: map.roles[0], originalRoles: map.roles, shared: map.shared, skills: map.skillsOnComputer, changed: false, disabled: false })
  expect(backend.readTaste).not.toHaveBeenCalled()
  await button(wrapper, 'Edit taste notes').trigger('click'); await flushPromises()
  await wrapper.get('textarea').setValue('Use quiet colours.')
  expect(wrapper.vm.pendingTaste()).toEqual({ id: 'designer', text: 'Use quiet colours.', version: 'taste-version' })
  expect(wrapper.vm.hasUnsavedTaste()).toBe(true)
  await button(wrapper, 'Save Designer').trigger('click')
  expect(wrapper.emitted('save')).toEqual([[{ id: 'designer', text: 'Use quiet colours.', version: 'taste-version' }]])
  expect(wrapper.text()).toContain('Not saved yet')
  await wrapper.setProps({ original: { ...map.roles[0]!, taste: { ...map.roles[0]!.taste!, bytes: 18 } } })
  expect(wrapper.text()).not.toContain('Not saved yet')
})

it('opens missing taste locally and saves its empty version', async () => {
  const map = roleMap()
  const backend = fakeBackend({ readTaste: vi.fn().mockRejectedValue({ message: 'That role is no longer here.' }) })
  const wrapper = screen(RoleEditor, backend, { assistant, role: map.roles[1], roles: map.roles, shared: map.shared, skills: map.skillsOnComputer, changed: false, disabled: false })
  await button(wrapper, 'Write taste notes').trigger('click'); await flushPromises()
  expect(wrapper.get<HTMLTextAreaElement>('textarea').element.value).toBe('')
  expect(backend.readTaste).not.toHaveBeenCalled()
  await wrapper.get('textarea').setValue('Explain the evidence.')
  await button(wrapper, 'Save Research').trigger('click')
  expect(wrapper.emitted('save')).toEqual([[{ id: 'research', text: 'Explain the evidence.', version: '' }]])
})
