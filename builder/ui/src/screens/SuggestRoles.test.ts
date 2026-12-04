import { flushPromises } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { assistant, button, fakeBackend, screen } from '../test-support'
import { roleMap } from './roles/test-data'
import SuggestRoles from './SuggestRoles.vue'

it('shows the suggestion, its explanation and saves the received skills folder exactly', async () => {
  const backend = fakeBackend({ suggestRoles: vi.fn().mockResolvedValue(roleMap()), saveRoles: vi.fn().mockResolvedValue(roleMap()) })
  const wrapper = screen(SuggestRoles, backend, { assistant, next: true }); await flushPromises()
  expect(wrapper.text()).toContain('How Voice drew these')
  expect(wrapper.text()).toContain('Voice read none of your history for this.')
  expect(wrapper.text()).toContain(`Next: your permission. You can change ${assistant.name}'s roles later, in Roles.`)
  await button(wrapper, 'Use these roles').trigger('click'); await flushPromises()
  expect(backend.saveRoles).toHaveBeenCalledWith(expect.objectContaining({ version: 'loaded-version', skillsDir: '~/.claude/skills', roles: expect.any(Array), shared: roleMap().shared, taste: null }))
  expect(wrapper.emitted('used')?.[0]).toEqual([roleMap()])
})
it('changes a suggested role and retains the draft while returning to the table', async () => {
  const backend = fakeBackend({ suggestRoles: vi.fn().mockResolvedValue(roleMap()), saveRoles: vi.fn().mockResolvedValue(roleMap()) })
  const wrapper = screen(SuggestRoles, backend, { assistant }); await flushPromises()
  await button(wrapper, 'Change them first').trigger('click')
  await wrapper.get('[aria-label="Role name"]').setValue('Writer')
  await button(wrapper, 'Back to the suggestion').trigger('click')
  await button(wrapper, 'Change them first').trigger('click')
  expect(wrapper.get<HTMLInputElement>('[aria-label="Role name"]').element.value).toBe('Writer')
  await button(wrapper, 'Use these roles').trigger('click'); await flushPromises()
  expect(backend.saveRoles).toHaveBeenCalledWith(expect.objectContaining({ roles: expect.arrayContaining([expect.objectContaining({ label: 'Writer' })]) }))
  expect(wrapper.emitted('used')).toHaveLength(1)
})

it('keeps the active taste edit when using changed roles', async () => {
  const backend = fakeBackend({ suggestRoles: vi.fn().mockResolvedValue(roleMap()), readTaste: vi.fn().mockResolvedValue({ text: 'Keep it simple.' }), saveRoles: vi.fn().mockResolvedValue(roleMap()) })
  const wrapper = screen(SuggestRoles, backend, { assistant }); await flushPromises()
  await button(wrapper, 'Change them first').trigger('click')
  await button(wrapper, 'Edit taste notes').trigger('click'); await flushPromises()
  await wrapper.get('textarea').setValue('Lead with the choice.')
  await button(wrapper, 'Use these roles').trigger('click'); await flushPromises()
  expect(backend.saveRoles).toHaveBeenCalledWith(expect.objectContaining({ taste: { id: 'designer', text: 'Lead with the choice.' } }))
})

it('saves taste drafts from every visited role before accepting the suggestion', async () => {
  const backend = fakeBackend({ suggestRoles: vi.fn().mockResolvedValue(roleMap()), readTaste: vi.fn().mockResolvedValue({ text: 'Keep it simple.' }), saveRoles: vi.fn().mockResolvedValue({ ...roleMap(), version: 'saved-version' }) })
  const wrapper = screen(SuggestRoles, backend, { assistant }); await flushPromises()
  await button(wrapper, 'Change them first').trigger('click')
  await button(wrapper, 'Edit taste notes').trigger('click'); await flushPromises()
  await wrapper.get('textarea').setValue('Lead with the choice.')
  await wrapper.get('.list-group button:nth-child(2)').trigger('click')
  await button(wrapper, 'Write taste notes').trigger('click')
  await wrapper.get('textarea').setValue('Explain the evidence.')
  await wrapper.get('.list-group button:last-child').trigger('click')
  await button(wrapper, 'Use these roles').trigger('click'); await flushPromises()
  expect(backend.saveRoles).toHaveBeenCalledTimes(2)
  expect(backend.saveRoles).toHaveBeenNthCalledWith(1, expect.objectContaining({ version: 'loaded-version', taste: { id: 'designer', text: 'Lead with the choice.' } }))
  expect(backend.saveRoles).toHaveBeenNthCalledWith(2, expect.objectContaining({ version: 'saved-version', taste: { id: 'research', text: 'Explain the evidence.' } }))
  expect(wrapper.emitted('used')).toHaveLength(1)
})
