import { flushPromises } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { assistant, button, deferred, fakeBackend, screen } from '../../test-support'
import ProviderChoice from './ProviderChoice.vue'

const server = { address: 'http://127.0.0.1:11434/', model: 'example-model', network: false }
const setting = { chosen: null, inUse: 'claude-code', server } as const

it.each([
  ['self-hosted', 'claude-code', 'self-hosted'],
  ['claude-code', 'self-hosted', 'claude-code'],
  [null, 'self-hosted', 'self-hosted'],
  [null, 'claude-code', 'claude-code'],
] as const)('preselects chosen %s before in-use %s', async (chosen, inUse, selected) => {
  const answer = { ...setting, chosen, inUse }
  const backend = fakeBackend({ assistantProvider: vi.fn().mockResolvedValue(answer) })
  const wrapper = screen(ProviderChoice, backend, { assistant })
  expect(button(wrapper, 'Use this').attributes('disabled')).toBeDefined()
  await flushPromises()
  expect(backend.assistantProvider).toHaveBeenCalledExactlyOnceWith({ slug: assistant.slug })
  expect(wrapper.get<HTMLInputElement>(`input[value="${selected}"]`).element.checked).toBe(true)
  expect(wrapper.emitted('loaded')).toEqual([[answer]])
  expect(button(wrapper, 'Use this').attributes('disabled') !== undefined).toBe(chosen !== null)
  if (!chosen) expect(wrapper.text()).toContain(`You haven't chosen yet, so Voice uses ${inUse === 'claude-code' ? 'Claude Code' : 'your model server'} for now.`)
})
it('disables a missing server and explains how to set one up', async () => {
  const wrapper = screen(ProviderChoice, fakeBackend({ assistantProvider: vi.fn().mockResolvedValue({ ...setting, server: null }) }), { assistant })
  await flushPromises()
  expect(wrapper.get('input[value="self-hosted"]').attributes('disabled')).toBeDefined()
  expect(wrapper.text()).toContain('Set up a model server for this assistant first. For now that is done in the terminal, with voice self-hosted set.')
  expect(wrapper.text()).toContain('Your own Claude Code, signed in below.')
})
it.each([false, true])('shows the server address, model and network=%s', async network => {
  const wrapper = screen(ProviderChoice, fakeBackend({ assistantProvider: vi.fn().mockResolvedValue({ ...setting, server: { ...server, network } }) }), { assistant })
  await flushPromises()
  expect(wrapper.text()).toContain(`${server.model} at ${server.address}, ${network ? 'on your own network.' : 'on this computer.'}`)
  expect(wrapper.text()).toContain('Nothing goes to an AI company.')
})
it('saves once, blocks repeat saves, announces the answer and emits it', async () => {
  const saved = { ...setting, chosen: 'self-hosted', inUse: 'self-hosted' } as const
  const pending = deferred<typeof saved>()
  const backend = fakeBackend({ assistantProvider: vi.fn().mockResolvedValue(setting), setAssistantProvider: vi.fn().mockReturnValue(pending.promise) })
  const wrapper = screen(ProviderChoice, backend, { assistant })
  await flushPromises()
  await wrapper.get('input[value="self-hosted"]').setValue(true)
  await button(wrapper, 'Use this').trigger('click')
  expect(button(wrapper, 'Use this').attributes('disabled')).toBeDefined()
  await button(wrapper, 'Use this').trigger('click')
  expect(backend.setAssistantProvider).toHaveBeenCalledExactlyOnceWith({ slug: assistant.slug, provider: 'self-hosted' })
  pending.resolve(saved); await flushPromises()
  expect(wrapper.get('[role="status"]').text()).toBe(`Saved. ${assistant.name} now uses your model server.`)
  expect(wrapper.emitted('changed')).toEqual([[saved]])
  expect(button(wrapper, 'Use this').attributes('disabled')).toBeDefined()
})
it.each([
  [new Error('private path'), "Voice couldn't save the choice. Try again."],
  [{ message: 'A build is running.' }, 'A build is running.'],
])('shows a safe save error', async (failure, message) => {
  const wrapper = screen(ProviderChoice, fakeBackend({ assistantProvider: vi.fn().mockResolvedValue(setting), setAssistantProvider: vi.fn().mockRejectedValue(failure) }), { assistant })
  await flushPromises()
  await button(wrapper, 'Use this').trigger('click'); await flushPromises()
  expect(wrapper.get('.alert-danger').text()).toBe(message)
  expect(wrapper.emitted('changed')).toBeUndefined()
})
it('shows the safe load error and keeps saving disabled', async () => {
  const backend = fakeBackend({ assistantProvider: vi.fn().mockRejectedValue(new Error('private path')) })
  const wrapper = screen(ProviderChoice, backend, { assistant })
  await flushPromises()
  expect(wrapper.emitted('unavailable')).toEqual([[]])
  expect(wrapper.get('.alert-danger').text()).toBe("Voice couldn't read which AI this assistant uses. Close it and open it again.")
  expect(button(wrapper, 'Use this').attributes('disabled')).toBeDefined()
})
