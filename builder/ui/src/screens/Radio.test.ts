import { flushPromises } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { button, deferred, fakeBackend, screen } from '../test-support'
import type { RadioCallRequest } from '../types/generated/RadioCallRequest'
import Radio from './Radio.vue'

const stopped = { message: "Radio isn't running on this computer." }
const member = { kind: 'human', name: 'Robin Vale' }
const answers: Record<string, unknown> = {
  about: { ok: true, about: { state: 'running', started_at: 1700000000, version: '0.4.0', installed_by: 'voice', installed_version: '0.4.0', apps: [{ app: 'voice', app_version: '0.1.2', members: 2 }] } },
  computer_list: { ok: false, error: 'not in a fleet' },
  list_rooms: { ok: true, rooms: [{ id: 'desk', home: 'k1', title: 'Release planning', created: 1700000000, last_seq: 1 }] },
  read: { ok: true, messages: [{ seq: 1, kind: 'post', author_host: 'k1', author: member, body: 'Hold the land.', sent_at: 1700000001 }] },
  status: { ok: true, status: [] },
  deliberation_state: { ok: false, error: 'not a deliberation' },
  log_read: { ok: true, log: { lines: ['2023-11-14T22:13:20Z serve start'], cursor: 1, more: false, reset: false } },
  post: { ok: true, seq: 2 },
}
const running = () => vi.fn(async ({ op }: RadioCallRequest): Promise<unknown> => answers[op])

it("shows Radio's rooms in Voice's words, through the bridge", async () => {
  const radioCall = running()
  const wrapper = screen(Radio, fakeBackend({ radioCall })); await flushPromises()
  expect(wrapper.get('h1').text()).toBe('Radio')
  expect(wrapper.text()).toContain('Release planning')
  expect(wrapper.text()).toContain('Version 0.4.0')
  expect(wrapper.text()).toContain('used by voice')
  expect(wrapper.findAll('.nav-link').map(link => link.text())).toEqual(['Rooms', 'Panels', 'Computers', 'Status and log'])
  expect(radioCall).toHaveBeenCalledWith({ op: 'about', request: {} })
  expect(radioCall).toHaveBeenCalledWith({ op: 'list_rooms', request: { limit: 500 } })
})

it('posts as the person this computer names', async () => {
  const radioCall = running()
  const wrapper = screen(Radio, fakeBackend({ radioCall })); await flushPromises()
  await wrapper.get('textarea').setValue('Go ahead.')
  await button(wrapper, 'Send').trigger('click'); await flushPromises()
  expect(radioCall).toHaveBeenCalledWith({ op: 'post', request: { room: 'desk', author: member, body: 'Go ahead.' } })
})

it.each([
  ['no readable answer', async () => null, "Radio's answer couldn't be read; check the room before sending again."],
  ['a refusal', async () => ({ ok: false, error: 'not allowed' }), 'Radio refused it: not allowed'],
  ['a stopped Radio', async () => { throw stopped }, "Radio isn't reachable, so nothing was sent."],
])('says what became of a post after %s, and keeps its text', async (_, answer: () => Promise<unknown>, said) => {
  const read = running()
  const wrapper = screen(Radio, fakeBackend({ radioCall: vi.fn((request: RadioCallRequest) => request.op === 'post' ? answer() : read(request)) })); await flushPromises()
  await wrapper.get('textarea').setValue('Go ahead.')
  await button(wrapper, 'Send').trigger('click'); await flushPromises()
  expect(wrapper.get('.invalid-feedback').text()).toBe(said)
  expect(wrapper.get('textarea').element.value).toBe('Go ahead.')
})

it('waits for the name before it shows the screen, and says when there is none', async () => {
  const name = deferred<string>()
  const radioCall = running()
  const wrapper = screen(Radio, fakeBackend({ radioCall, radioPerson: vi.fn().mockReturnValue(name.promise) })); await flushPromises()
  expect(wrapper.get('[role="status"]').text()).toBe('Opening Radio…')
  expect(radioCall).not.toHaveBeenCalled()
  name.reject({ message: "Voice couldn't look for your assistants. Close it and open it again." }); await flushPromises()
  expect(wrapper.get('[role="alert"]').text()).toBe("Voice couldn't look for your assistants. Close it and open it again.")
  expect(wrapper.find('.radio-screen').exists()).toBe(false)
  expect(radioCall).not.toHaveBeenCalled()
})

it('starts a stopped Radio once, then reads it again', async () => {
  const radioCall = vi.fn().mockRejectedValue(stopped)
  const started = deferred<void>()
  const radioStart = vi.fn().mockReturnValue(started.promise)
  const wrapper = screen(Radio, fakeBackend({ radioCall, radioStart })); await flushPromises()
  expect(wrapper.text()).toContain("Radio isn't running")
  await button(wrapper, 'Start Radio').trigger('click')
  await button(wrapper, 'Start Radio').trigger('click')
  expect(radioStart).toHaveBeenCalledOnce()
  expect(wrapper.get('[role="status"]').text()).toBe('Starting Radio…')
  radioCall.mockImplementation(running())
  started.resolve(); await flushPromises()
  expect(wrapper.text()).not.toContain('Starting Radio…')
  expect(wrapper.text()).not.toContain("Radio isn't running")
  expect(wrapper.text()).toContain('Release planning')
})

it("says why Radio didn't start, and clears it at the next try", async () => {
  const radioStart = vi.fn().mockRejectedValueOnce({ message: "Radio couldn't be installed on this computer." }).mockReturnValue(new Promise(() => {}))
  const wrapper = screen(Radio, fakeBackend({ radioStart })); await flushPromises()
  await button(wrapper, 'Start Radio').trigger('click'); await flushPromises()
  expect(wrapper.get('.alert-danger').text()).toBe("Radio couldn't be installed on this computer.")
  await button(wrapper, 'Start Radio').trigger('click'); await flushPromises()
  expect(radioStart).toHaveBeenCalledTimes(2)
  expect(wrapper.find('.alert-danger').exists()).toBe(false)
})

it('restarts Radio and shows its log from the status page, with no off switch', async () => {
  const backend = fakeBackend({ radioCall: running(), radioShowLog: vi.fn().mockRejectedValue({ message: "Radio hasn't written a log on this computer yet." }) })
  const wrapper = screen(Radio, backend); await flushPromises()
  await wrapper.findAll('.nav-link').at(-1)!.trigger('click'); await flushPromises()
  expect(wrapper.text()).not.toContain('To turn Radio off')
  expect(wrapper.get('pre').text()).toContain('serve start')
  await button(wrapper, 'Restart').trigger('click'); await flushPromises()
  expect(backend.radioRestart).toHaveBeenCalledOnce()
  await button(wrapper, 'Open the file').trigger('click'); await flushPromises()
  expect(backend.radioShowLog).toHaveBeenCalledOnce()
  expect(wrapper.get('.alert-danger').text()).toBe("Radio hasn't written a log on this computer yet.")
})
