import { DOMWrapper, flushPromises } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { assistant, button, fakeBackend, screen } from '../../test-support'
import RolesEditor from './RolesEditor.vue'
import { roleMap } from './test-data'

it('moves kinds and skills, marks changes and saves the complete draft with its loaded version', async () => {
  const backend = fakeBackend({ saveRoles: vi.fn().mockResolvedValue(roleMap()) })
  const wrapper = screen(RolesEditor, backend, { assistant, roles: roleMap(), mode: 'manage' })
  await wrapper.get('[aria-label="Add a kind of decision"]').setValue('scope')
  await wrapper.get('[aria-label="Add a skill"]').setValue('research')
  await wrapper.get('[aria-label="research-methods"]').trigger('click')
  expect(wrapper.text()).toContain('Not saved yet')
  await button(wrapper, 'Save Designer').trigger('click'); await flushPromises()
  expect(backend.saveRoles).toHaveBeenCalledWith({ slug: assistant.slug, version: 'loaded-version', skillsDir: '~/.claude/skills', roles: [
    { id: 'designer', label: 'Designer', kinds: ['layout', 'scope'], skills: ['design-guide', 'research-methods'] },
    { id: 'research', label: 'Research', kinds: [], skills: [] },
  ], shared: [{ skill: 'planning', reason: 'Every role plans.' }], taste: null })
})

it('keeps the draft after a refused save and renders the plain backend sentence', async () => {
  const backend = fakeBackend({ saveRoles: vi.fn().mockRejectedValue({ message: 'These roles changed. Look again.' }) })
  const wrapper = screen(RolesEditor, backend, { assistant, roles: roleMap(), mode: 'manage' })
  await wrapper.get('[aria-label="Role name"]').setValue('Writer')
  await button(wrapper, 'Save Writer').trigger('click'); await flushPromises()
  expect(wrapper.get('.alert-danger').text()).toBe('These roles changed. Look again.')
  expect(wrapper.get<HTMLInputElement>('[aria-label="Role name"]').element.value).toBe('Writer')
  expect(wrapper.text()).toContain('Not saved yet')
})

it('reads taste only on request, edits it and shows its file by id', async () => {
  const backend = fakeBackend({ readTaste: vi.fn().mockResolvedValue({ text: 'Keep it clear.', version: 'taste-version' }), saveRoles: vi.fn().mockResolvedValue(roleMap()) })
  const wrapper = screen(RolesEditor, backend, { assistant, roles: roleMap(), mode: 'manage' })
  expect(backend.readTaste).not.toHaveBeenCalled()
  await button(wrapper, 'Edit taste notes').trigger('click'); await flushPromises()
  expect(backend.readTaste).toHaveBeenCalledExactlyOnceWith({ slug: assistant.slug, id: 'designer' })
  expect(wrapper.get<HTMLTextAreaElement>('textarea').element.value).toBe('Keep it clear.')
  await wrapper.get('textarea').setValue('Use quiet colours.')
  await button(wrapper, 'Show the file').trigger('click'); await flushPromises()
  expect(backend.showTasteFile).toHaveBeenCalledWith({ slug: assistant.slug, id: 'designer' })
  await button(wrapper, 'Save Designer').trigger('click'); await flushPromises()
  expect(backend.saveRoles).toHaveBeenCalledWith(expect.objectContaining({ taste: { id: 'designer', text: 'Use quiet colours.', version: 'taste-version' } }))
})

it('removes a role by moving its kinds and skills to the chosen role', async () => {
  const backend = fakeBackend({ saveRoles: vi.fn().mockResolvedValue(roleMap()) })
  const wrapper = screen(RolesEditor, backend, { assistant, roles: roleMap(), mode: 'manage' })
  await button(wrapper, 'Remove this role').trigger('click')
  expect(wrapper.text()).toContain('The taste notes file stays in the folder.')
  await wrapper.get('[aria-label="Move them to"]').setValue('research')
  await button(wrapper, 'Remove Designer').trigger('click'); await flushPromises()
  expect(backend.saveRoles).toHaveBeenCalledWith(expect.objectContaining({ roles: [
    { id: 'research', label: 'Research', kinds: ['scope', 'layout'], skills: ['research-methods', 'design-guide'] },
  ] }))
})

it('requires a reason for shared skills before saving', async () => {
  const backend = fakeBackend()
  const wrapper = screen(RolesEditor, backend, { assistant, roles: roleMap(), mode: 'manage', initialActive: 'shared' })
  await wrapper.get('[aria-label="Share another skill"]').setValue('release')
  await wrapper.get('[aria-label="release-notes"]').trigger('click')
  await button(wrapper, 'Save shared skills').trigger('click'); await flushPromises()
  expect(backend.saveRoles).not.toHaveBeenCalled()
  expect(wrapper.text()).toContain('Give every shared skill a reason.')
})

it('is read-only on this computer when the backend says so', () => {
  const wrapper = screen(RolesEditor, fakeBackend(), { assistant, roles: { ...roleMap(), editable: false, notEditable: 'Edit roles on the build computer.' }, mode: 'manage' })
  expect(wrapper.get('.alert-info').text()).toBe('Edit roles on the build computer.')
  expect(wrapper.findAll('input, select, textarea').every(item => item.attributes('disabled') !== undefined)).toBe(true)
  expect(button(wrapper, 'Save Designer').attributes('disabled')).toBeDefined()
})

it('focuses the add dialog, traps focus, closes on Escape and restores focus', async () => {
  const wrapper = screen(RolesEditor, fakeBackend(), { assistant, roles: roleMap(), mode: 'manage' })
  document.body.append(wrapper.element)
  const add = button(wrapper, 'Add a role')
  await add.trigger('click'); await flushPromises()
  const dialog = new DOMWrapper(document.body).get('[role="dialog"]')
  expect(dialog.attributes('aria-modal')).toBe('true')
  expect(document.activeElement).toBe(dialog.get('input').element)
  await dialog.trigger('keydown', { key: 'Escape' }); await flushPromises()
  expect(document.body.querySelector('[role="dialog"]')).toBeNull()
  expect(document.activeElement).toBe(add.element)
})

it('adds a role immediately with a backend-assigned id and moves its kinds and skills in the whole draft', async () => {
  const map = roleMap()
  const backend = fakeBackend({ saveRoles: vi.fn().mockResolvedValue({ ...map, roles: [...map.roles, { id: 'builder', label: 'Builder', kinds: ['scope'], skills: ['design-guide'], taste: null }] }) })
  const wrapper = screen(RolesEditor, backend, { assistant, roles: map, mode: 'manage' })
  await button(wrapper, 'Add a role').trigger('click'); await flushPromises()
  const dialog = new DOMWrapper(document.body).get('[role="dialog"]')
  await dialog.get('#new-role').setValue('Builder')
  await dialog.get('#new-kind').setValue('scope')
  await dialog.get('#new-skill').setValue('design')
  await dialog.get('[aria-label="design-guide"]').trigger('click')
  await dialog.findAll('button').find(item => item.text() === 'Add the role')!.trigger('click'); await flushPromises()
  expect(backend.saveRoles).toHaveBeenCalledExactlyOnceWith({ slug: assistant.slug, version: 'loaded-version', skillsDir: '~/.claude/skills', roles: [
    { id: 'designer', label: 'Designer', kinds: ['layout'], skills: [] },
    { id: 'research', label: 'Research', kinds: [], skills: ['research-methods'] },
    { id: null, label: 'Builder', kinds: ['scope'], skills: ['design-guide'] },
  ], shared: map.shared, taste: null })
  expect(new DOMWrapper(document.body).find('[role="dialog"]').exists()).toBe(false)
})

it('shares a new skill with a reason while saving all existing roles and shared skills', async () => {
  const backend = fakeBackend({ saveRoles: vi.fn().mockResolvedValue(roleMap()) })
  const wrapper = screen(RolesEditor, backend, { assistant, roles: roleMap(), mode: 'manage', initialActive: 'shared' })
  await wrapper.get('[aria-label="Why release-notes is shared"]').setValue('Every role writes release notes.')
  await button(wrapper, 'Save shared skills').trigger('click'); await flushPromises()
  expect(backend.saveRoles).toHaveBeenCalledWith(expect.objectContaining({ version: 'loaded-version', roles: roleMap().roles.map(({ taste: _taste, ...role }) => role), shared: [...roleMap().shared, { skill: 'release-notes', reason: 'Every role writes release notes.' }] }))
})

it('assigns an unowned skill to the selected role, opens it and leaves the draft unsaved', async () => {
  const backend = fakeBackend()
  const wrapper = screen(RolesEditor, backend, { assistant, roles: roleMap(), mode: 'manage' })
  await wrapper.get('[aria-label="Role for release-notes"]').setValue('research')
  await button(wrapper, 'Give it this role').trigger('click')
  expect(wrapper.get('[aria-current="true"] .fw-bold').text()).toBe('Research')
  expect(wrapper.get('.col-8').text()).toContain('release-notes')
  expect(wrapper.get('.col-8').text()).toContain('Not saved yet')
  expect(backend.saveRoles).not.toHaveBeenCalled()
})
it('shares an unowned skill, opens shared skills and keeps its reason input while typing', async () => {
  const backend = fakeBackend()
  const wrapper = screen(RolesEditor, backend, { assistant, roles: roleMap(), mode: 'manage' })
  await button(wrapper, 'Share it with every role').trigger('click')
  expect(wrapper.get('[aria-current="true"] .fw-bold').text()).toBe('Shared skills')
  const reason = wrapper.get('[aria-label="Why release-notes is shared"]')
  await reason.setValue('Every role writes.')
  expect(wrapper.get<HTMLInputElement>('[aria-label="Why release-notes is shared"]').element.value).toBe('Every role writes.')
  expect(backend.saveRoles).not.toHaveBeenCalled()
})

it('omits unchanged taste, sends the loaded version for edits, and keeps a refused draft', async () => {
  const message = "Designer's taste notes changed since you opened them. Open them again, then save."
  const backend = fakeBackend({
    readTaste: vi.fn().mockResolvedValue({ text: 'Keep it clear.', version: 'taste-version' }),
    saveRoles: vi.fn().mockResolvedValue(roleMap()),
  })
  const wrapper = screen(RolesEditor, backend, { assistant, roles: roleMap(), mode: 'manage' })
  await button(wrapper, 'Edit taste notes').trigger('click'); await flushPromises()
  await button(wrapper, 'Save Designer').trigger('click'); await flushPromises()
  expect(backend.saveRoles).toHaveBeenLastCalledWith(expect.objectContaining({ taste: null }))
  await wrapper.get('textarea').setValue('Use quiet colours.')
  vi.mocked(backend.saveRoles).mockRejectedValueOnce({ message })
  await button(wrapper, 'Save Designer').trigger('click'); await flushPromises()
  expect(backend.saveRoles).toHaveBeenLastCalledWith(expect.objectContaining({ taste: { id: 'designer', text: 'Use quiet colours.', version: 'taste-version' } }))
  expect(wrapper.get('.alert-danger').text()).toBe(message)
  expect(wrapper.get<HTMLTextAreaElement>('textarea').element.value).toBe('Use quiet colours.')
  expect(wrapper.text()).toContain('Not saved yet')
  vi.mocked(backend.readTaste).mockResolvedValueOnce({ text: 'The file changed.', version: 'new-version' })
  const reopen = button(wrapper, 'Open them again')
  expect(reopen.classes()).toEqual(expect.arrayContaining(['btn', 'btn-outline-secondary', 'btn-sm']))
  await reopen.trigger('click'); await flushPromises()
  expect(backend.readTaste).toHaveBeenLastCalledWith({ slug: assistant.slug, id: 'designer' })
  expect(backend.readTaste).toHaveBeenCalledTimes(2)
  expect(wrapper.get<HTMLTextAreaElement>('textarea').element.value).toBe('The file changed.')
  expect(wrapper.findAll('button').some(item => item.text() === 'Open them again')).toBe(false)
  await wrapper.get('textarea').setValue('A fresh edit.')
  await button(wrapper, 'Save Designer').trigger('click'); await flushPromises()
  expect(backend.saveRoles).toHaveBeenLastCalledWith(expect.objectContaining({ taste: { id: 'designer', text: 'A fresh edit.', version: 'new-version' } }))
})

it.each(['designer', 'research'])('acknowledges saved taste after a partial save with %s active', async active => {
  const backend = fakeBackend({
    readTaste: vi.fn().mockResolvedValue({ text: 'Keep it clear.', version: 'taste-version' }),
    saveRoles: vi.fn().mockResolvedValueOnce({ ...roleMap(), version: 'saved-version' })
      .mockRejectedValue({ message: "Research's taste notes changed since you opened them. Open them again, then save." }),
  })
  const wrapper = screen(RolesEditor, backend, { assistant, roles: roleMap(), mode: 'suggestion' })
  await button(wrapper, 'Edit taste notes').trigger('click'); await flushPromises()
  await wrapper.get('textarea').setValue('Use quiet colours.')
  await wrapper.get('.list-group button:nth-child(2)').trigger('click')
  await button(wrapper, 'Write taste notes').trigger('click')
  await wrapper.get('textarea').setValue('Explain the evidence.')
  if (active === 'designer') await wrapper.get('.list-group button:first-child').trigger('click')
  await wrapper.vm.useRoles(); await flushPromises()
  expect(backend.saveRoles).toHaveBeenCalledTimes(2)
  expect(wrapper.emitted('saved')).toBeUndefined()
  await wrapper.get('.list-group button:first-child').trigger('click')
  expect(wrapper.get('.col-8').text()).not.toContain('Not saved yet')
  expect(wrapper.find('textarea').exists()).toBe(false)
  await wrapper.vm.useRoles(); await flushPromises()
  expect(backend.saveRoles).toHaveBeenCalledTimes(3)
  expect(vi.mocked(backend.saveRoles).mock.calls.map(([request]) => request.taste?.id)).toEqual(['designer', 'research', 'research'])
  expect(backend.saveRoles).toHaveBeenLastCalledWith(expect.objectContaining({ version: 'saved-version', taste: { id: 'research', text: 'Explain the evidence.', version: '' } }))
})

it.each([
  ['design-guide has no role.', false],
  ["Example's roles changed since you opened them. Look again.", false],
  ["Designer's taste notes changed since you opened them. Open them again, then save.", true],
])('offers to reopen taste only for a stale-taste refusal: %s', async (message, reopen) => {
  const backend = fakeBackend({
    readTaste: vi.fn().mockResolvedValue({ text: 'Keep it clear.', version: 'taste-version' }),
    saveRoles: vi.fn().mockRejectedValue({ message }),
  })
  const wrapper = screen(RolesEditor, backend, { assistant, roles: roleMap(), mode: 'manage' })
  await button(wrapper, 'Edit taste notes').trigger('click'); await flushPromises()
  await wrapper.get('textarea').setValue('Use quiet colours.')
  await button(wrapper, 'Save Designer').trigger('click'); await flushPromises()
  expect(wrapper.get('.alert-danger').text()).toBe(message)
  expect(wrapper.findAll('button').some(item => item.text() === 'Open them again')).toBe(reopen)
})

it('clears a late reload refusal by its role id while another role is selected', async () => {
  const map = roleMap()
  map.roles[1]!.taste = { file: 'facets/research.md', bytes: 12, changedOn: '2026-12-04' }
  const backend = fakeBackend({
    readTaste: vi.fn().mockResolvedValue({ text: 'Keep it clear.', version: 'taste-version' }),
    saveRoles: vi.fn()
      .mockRejectedValueOnce({ message: "Designer's taste notes changed since you opened them. Open them again, then save." })
      .mockRejectedValueOnce({ message: "Research's taste notes changed since you opened them. Open them again, then save." }),
  })
  const wrapper = screen(RolesEditor, backend, { assistant, roles: map, mode: 'manage' })
  for (const [index, label] of [[1, 'Designer'], [2, 'Research']] as const) {
    await wrapper.get(`.list-group button:nth-child(${index})`).trigger('click')
    await button(wrapper, 'Edit taste notes').trigger('click'); await flushPromises()
    await wrapper.get('textarea').setValue('Use quiet colours.')
    await button(wrapper, `Save ${label}`).trigger('click'); await flushPromises()
    expect(button(wrapper, 'Open them again')).toBeDefined()
  }
  let finish!: (taste: { text: string; version: string }) => void
  vi.mocked(backend.readTaste).mockReturnValueOnce(new Promise(resolve => { finish = resolve }))
  await wrapper.get('.list-group button:first-child').trigger('click')
  await button(wrapper, 'Open them again').trigger('click')
  await wrapper.get('.list-group button:nth-child(2)').trigger('click')
  finish({ text: 'New notes.', version: 'new-version' }); await flushPromises()
  expect(wrapper.get('[aria-current="true"] .fw-bold').text()).toBe('Research')
  expect(wrapper.findAll('button').some(item => item.text() === 'Open them again')).toBe(true)
  await wrapper.get('.list-group button:first-child').trigger('click')
  expect(wrapper.get<HTMLTextAreaElement>('textarea').element.value).toBe('New notes.')
  expect(wrapper.findAll('button').some(item => item.text() === 'Open them again')).toBe(false)
})
