import { flushPromises } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { assistant, button, deferred, fakeBackend, screen } from '../../test-support'
import ProviderChoice from './ProviderChoice.vue'

const server = { address: 'http://127.0.0.1:11434/', model: 'example-model', network: false }
const setting = { chosen: null, inUse: 'claude-code', server, command: null } as const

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

const command = { program: '/invented/command', model: 'invented:small', reach: 'own-machines', consentedOn: null } as const
const commandWarning = "Voice can't make your command tool-less. It runs as you, with your files, so if it starts an AI agent that can use tools, what a step's records say could lead that agent to read or change your files. Use a command that only answers, or one that keeps its agent to a read-only sandbox."

it('disables a missing command, explains setup and refuses saving it', async () => {
  const backend = fakeBackend({ assistantProvider: vi.fn().mockResolvedValue({ ...setting, chosen: 'claude-code' }) })
  const wrapper = screen(ProviderChoice, backend, { assistant })
  await flushPromises()
  const radio = wrapper.get<HTMLInputElement>('input[value="command"]')
  expect(radio.attributes('disabled')).toBeDefined()
  expect(radio.attributes('aria-describedby')).toBe('provider-command-help')
  expect(wrapper.get('#provider-command-help').text()).toBe('Set up your own command for this assistant first. For now that is done in the terminal, with voice provider command set.')
  expect(wrapper.text()).not.toContain("Voice can't make your command tool-less.")
  await radio.trigger('click')
  expect(radio.element.checked).toBe(false)
  expect(button(wrapper, 'Use this').attributes('disabled')).toBeDefined()
  await button(wrapper, 'Use this').trigger('click')
  expect(backend.setAssistantProvider).not.toHaveBeenCalled()
})
it.each([
  ['own-machines', null, "/invented/command, running invented:small. You said it runs on your own computers. Voice can't check that."],
  ['third-party', '2026-01-02', '/invented/command, running invented:small. It sends what it reads to an AI company, which you agreed to on 2026-01-02.'],
  ['third-party', null, '/invented/command, running invented:small. It sends what it reads to an AI company.'],
] as const)('describes command reach %s and consent %s exactly', async (reach, consentedOn, description) => {
  const wrapper = screen(ProviderChoice, fakeBackend({ assistantProvider: vi.fn().mockResolvedValue({ ...setting, command: { ...command, reach, consentedOn } }) }), { assistant })
  await flushPromises()
  const radio = wrapper.get('input[value="command"]')
  expect(radio.attributes('disabled')).toBeUndefined()
  const help = wrapper.get(`#${radio.attributes('aria-describedby')}`)
  expect(help.findAll('.form-check-description').map(line => line.text())).toEqual([description, commandWarning])
  expect(help.get('strong').text()).toBe("Voice can't make your command tool-less.")
})
it.each(['command', null] as const)('selects command with chosen %s', async chosen => {
  const wrapper = screen(ProviderChoice, fakeBackend({ assistantProvider: vi.fn().mockResolvedValue({ ...setting, chosen, inUse: 'command', command }) }), { assistant })
  await flushPromises()
  expect(wrapper.get<HTMLInputElement>('input[value="command"]').element.checked).toBe(true)
  if (!chosen) expect(wrapper.text()).toContain("You haven't chosen yet, so Voice uses your own command for now.")
})
it('saves the command once and announces the choice', async () => {
  const saved = { ...setting, chosen: 'command', inUse: 'command', command } as const
  const backend = fakeBackend({ assistantProvider: vi.fn().mockResolvedValue({ ...setting, command }), setAssistantProvider: vi.fn().mockResolvedValue(saved) })
  const wrapper = screen(ProviderChoice, backend, { assistant })
  await flushPromises()
  await wrapper.get('input[value="command"]').setValue(true)
  await button(wrapper, 'Use this').trigger('click')
  await button(wrapper, 'Use this').trigger('click')
  await flushPromises()
  expect(backend.setAssistantProvider).toHaveBeenCalledExactlyOnceWith({ slug: assistant.slug, provider: 'command' })
  expect(wrapper.get('[role="status"]').text()).toBe(`Saved. ${assistant.name} now uses your own command.`)
  expect(wrapper.emitted('changed')).toEqual([[saved]])
})

it('blocks saving an in-use command whose setup is missing', async () => {
  const backend = fakeBackend({ assistantProvider: vi.fn().mockResolvedValue({ ...setting, inUse: 'command' }) })
  const wrapper = screen(ProviderChoice, backend, { assistant })
  await flushPromises()
  expect(button(wrapper, 'Use this').attributes('disabled')).toBeDefined()
  await button(wrapper, 'Use this').trigger('click')
  expect(backend.setAssistantProvider).not.toHaveBeenCalled()
})
