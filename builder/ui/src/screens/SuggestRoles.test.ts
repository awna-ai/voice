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
  const backend = fakeBackend({ suggestRoles: vi.fn().mockResolvedValue(roleMap()), readTaste: vi.fn().mockResolvedValue({ text: 'Keep it simple.', version: 'taste-version' }), saveRoles: vi.fn().mockResolvedValue(roleMap()) })
  const wrapper = screen(SuggestRoles, backend, { assistant }); await flushPromises()
  await button(wrapper, 'Change them first').trigger('click')
  await button(wrapper, 'Edit taste notes').trigger('click'); await flushPromises()
  await wrapper.get('textarea').setValue('Lead with the choice.')
  await button(wrapper, 'Use these roles').trigger('click'); await flushPromises()
  expect(backend.saveRoles).toHaveBeenCalledWith(expect.objectContaining({ taste: { id: 'designer', text: 'Lead with the choice.', version: 'taste-version' } }))
})

it('saves taste drafts from every visited role before accepting the suggestion', async () => {
  const backend = fakeBackend({ suggestRoles: vi.fn().mockResolvedValue(roleMap()), readTaste: vi.fn().mockResolvedValue({ text: 'Keep it simple.', version: 'taste-version' }), saveRoles: vi.fn().mockResolvedValue({ ...roleMap(), version: 'saved-version' }) })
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
  expect(backend.saveRoles).toHaveBeenNthCalledWith(1, expect.objectContaining({ version: 'loaded-version', taste: { id: 'designer', text: 'Lead with the choice.', version: 'taste-version' } }))
  expect(backend.saveRoles).toHaveBeenNthCalledWith(2, expect.objectContaining({ version: 'saved-version', taste: { id: 'research', text: 'Explain the evidence.', version: '' } }))
  expect(wrapper.emitted('used')).toHaveLength(1)
})

it('writes taste for a suggestion without a saved map without reading it', async () => {
  const map = roleMap()
  map.hasMap = false; map.version = 'none'
  for (const role of map.roles) role.taste = null
  const backend = fakeBackend({ suggestRoles: vi.fn().mockResolvedValue(map), readTaste: vi.fn().mockRejectedValue({ message: 'That role is no longer here.' }), saveRoles: vi.fn().mockResolvedValue(roleMap()) })
  const wrapper = screen(SuggestRoles, backend, { assistant }); await flushPromises()
  await button(wrapper, 'Change them first').trigger('click')
  await button(wrapper, 'Write taste notes').trigger('click'); await flushPromises()
  expect(wrapper.get<HTMLTextAreaElement>('textarea').element.value).toBe('')
  expect(backend.readTaste).not.toHaveBeenCalled()
  await wrapper.get('textarea').setValue('Choose quiet colours.')
  await button(wrapper, 'Use these roles').trigger('click'); await flushPromises()
  expect(backend.saveRoles).toHaveBeenCalledWith(expect.objectContaining({ taste: { id: 'designer', text: 'Choose quiet colours.', version: '' } }))
})

it('offers reopening on the refused role when saving several tastes stops partway', async () => {
  const backend = fakeBackend({
    suggestRoles: vi.fn().mockResolvedValue(roleMap()),
    readTaste: vi.fn().mockResolvedValue({ text: 'Keep it simple.', version: 'taste-version' }),
    saveRoles: vi.fn().mockResolvedValueOnce({ ...roleMap(), version: 'saved-version' }).mockRejectedValueOnce({ message: "Research's taste notes changed since you opened them. Open them again, then save." }).mockResolvedValue(roleMap()),
  })
  const wrapper = screen(SuggestRoles, backend, { assistant }); await flushPromises()
  await button(wrapper, 'Change them first').trigger('click')
  expect(wrapper.text()).not.toContain('Open them again')
  await button(wrapper, 'Edit taste notes').trigger('click'); await flushPromises()
  await wrapper.get('textarea').setValue('Quiet colours.')
  await wrapper.get('.list-group button:nth-child(2)').trigger('click')
  await button(wrapper, 'Write taste notes').trigger('click')
  await wrapper.get('textarea').setValue('Explain the evidence.')
  await wrapper.get('.list-group button:last-child').trigger('click')
  await button(wrapper, 'Use these roles').trigger('click'); await flushPromises()
  expect(backend.saveRoles).toHaveBeenCalledTimes(2)
  expect(wrapper.emitted('used')).toBeUndefined()
  await wrapper.get('.list-group button:first-child').trigger('click')
  expect(wrapper.findAll('button').some(item => item.text() === 'Open them again')).toBe(false)
  await wrapper.get('.list-group button:nth-child(2)').trigger('click')
  vi.mocked(backend.readTaste).mockResolvedValueOnce({ text: 'The file appeared.', version: 'file-version' })
  await button(wrapper, 'Open them again').trigger('click'); await flushPromises()
  expect(backend.readTaste).toHaveBeenLastCalledWith({ slug: assistant.slug, id: 'research' })
  expect(wrapper.get<HTMLTextAreaElement>('textarea').element.value).toBe('The file appeared.')
  expect(wrapper.findAll('button').some(item => item.text() === 'Open them again')).toBe(false)
  await wrapper.get('textarea').setValue('Explain the new evidence.')
  await button(wrapper, 'Use these roles').trigger('click'); await flushPromises()
  expect(backend.saveRoles).toHaveBeenCalledTimes(3)
  expect(backend.saveRoles).toHaveBeenLastCalledWith(expect.objectContaining({ version: 'saved-version', taste: { id: 'research', text: 'Explain the new evidence.', version: 'file-version' } }))
  expect(wrapper.emitted('used')).toHaveLength(1)
})

it('drops the pending taste when reopening returns exactly the refused draft', async () => {
  const backend = fakeBackend({
    suggestRoles: vi.fn().mockResolvedValue(roleMap()),
    readTaste: vi.fn().mockResolvedValueOnce({ text: 'Old taste.', version: 'old-version' }).mockResolvedValueOnce({ text: 'Same draft.', version: 'new-version' }),
    saveRoles: vi.fn().mockRejectedValueOnce({ message: "Designer's taste notes changed since you opened them. Open them again, then save." }).mockResolvedValue(roleMap()),
  })
  const wrapper = screen(SuggestRoles, backend, { assistant }); await flushPromises()
  await button(wrapper, 'Change them first').trigger('click')
  await button(wrapper, 'Edit taste notes').trigger('click'); await flushPromises()
  await wrapper.get('textarea').setValue('Same draft.')
  await button(wrapper, 'Use these roles').trigger('click'); await flushPromises()
  await button(wrapper, 'Open them again').trigger('click'); await flushPromises()
  expect(wrapper.get<HTMLTextAreaElement>('textarea').element.value).toBe('Same draft.')
  await wrapper.get('.list-group button:last-child').trigger('click')
  await button(wrapper, 'Use these roles').trigger('click'); await flushPromises()
  expect(backend.saveRoles).toHaveBeenLastCalledWith(expect.objectContaining({ taste: null }))
})
