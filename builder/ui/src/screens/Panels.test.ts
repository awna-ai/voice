import { flushPromises, type VueWrapper } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { button, deferred, fakeBackend, panelDetail, screen } from '../test-support'
import type { PanelSummary } from '../types/generated/PanelSummary'
import Panels from './Panels.vue'
import NewPanel from './panels/NewPanel.vue'
import PanelRun from './panels/PanelRun.vue'

const sentence = 'Ask several of your assistants one question. They work it out in rounds and come back with a joint answer, with any disagreement in full.'
function action(wrapper: VueWrapper, text: string) {
  expect(wrapper.findAll('button').some(item => item.text() === text), `button ${text}`).toBe(true)
  return button(wrapper, text)
}

it('loads the list, introduces panels and shows the empty state', async () => {
  const call = deferred<PanelSummary[]>()
  const backend = fakeBackend({ listPanels: vi.fn().mockReturnValue(call.promise) })
  const wrapper = screen(Panels, backend)
  expect(wrapper.text()).toContain('Loading your panels…')
  expect(wrapper.findAll('h1, h2, h3').some(heading => heading.text() === 'Panels')).toBe(true)
  expect(wrapper.text()).toContain(sentence)
  expect(backend.listPanels).toHaveBeenCalledExactlyOnceWith()
  call.resolve([]); await flushPromises()
  expect(wrapper.text()).toContain('No panels yet.')
  expect(wrapper.text()).not.toContain('Loading your panels…')
  expect(action(wrapper, 'Ask a new panel').exists()).toBe(true)
})

it.each([{ error: { message: 'The panel records are unreadable.' }, text: 'The panel records are unreadable.' }, { error: new Error('private detail'), text: "Your panels couldn't be read. Try again." }])('shows list errors through failureMessage: $text', async ({ error, text }) => {
  const wrapper = screen(Panels, fakeBackend({ listPanels: vi.fn().mockRejectedValue(error) })); await flushPromises()
  expect(wrapper.text()).toContain(text)
  expect(wrapper.text()).not.toContain('private detail')
  expect(wrapper.text()).not.toContain('No panels yet.')
})

it('shows rows with statuses and opens the chosen row with its id', async () => {
  const rows = [{ ...panelDetail.summary, id: 'first', question: 'Which route?', status: 'closed', round: 2 }, { ...panelDetail.summary, id: 'second', question: 'Which tool?', status: 'stopped', round: 3 }]
  const wrapper = screen(Panels, fakeBackend({ listPanels: vi.fn().mockResolvedValue(rows) })); await flushPromises()
  const row = wrapper.findAll('button').find(item => item.text().includes('Which tool?'))
  expect(row).toBeDefined()
  expect(row!.text()).toContain('Stopped after round 3. You can carry on from here.')
  expect(wrapper.text()).toContain('Finished after round 2.')
  await row!.trigger('click')
  expect(wrapper.findComponent(PanelRun).exists()).toBe(true)
  expect(wrapper.getComponent(PanelRun).props()).toMatchObject({ id: 'second', start: null })
})

it('opens a new panel, cancels to the list and starts with its exact request', async () => {
  const wrapper = screen(Panels); await flushPromises()
  await action(wrapper, 'Ask a new panel').trigger('click')
  expect(wrapper.findComponent(NewPanel).exists()).toBe(true)
  wrapper.getComponent(NewPanel).vm.$emit('cancel'); await flushPromises()
  expect(wrapper.findComponent(NewPanel).exists()).toBe(false)
  await action(wrapper, 'Ask a new panel').trigger('click')
  const request = { question: 'Which route?', background: 'Keep it small.', kind: 'list:5', seats: ['pebble', 'quill'], timeBox: '15m' }
  wrapper.getComponent(NewPanel).vm.$emit('start', request); await flushPromises()
  expect(wrapper.findComponent(PanelRun).exists()).toBe(true)
  expect(wrapper.getComponent(PanelRun).props()).toMatchObject({ id: null, start: request })
})

it('forwards running and reloads the list when the run goes back', async () => {
  const backend = fakeBackend({ listPanels: vi.fn().mockResolvedValueOnce([panelDetail.summary]).mockResolvedValue([]) })
  const wrapper = screen(Panels, backend); await flushPromises()
  const row = wrapper.findAll('button').find(item => item.text().includes(panelDetail.summary.question))
  expect(row).toBeDefined()
  await row!.trigger('click')
  expect(wrapper.findComponent(PanelRun).exists()).toBe(true)
  wrapper.getComponent(PanelRun).vm.$emit('running', true)
  wrapper.getComponent(PanelRun).vm.$emit('running', false)
  expect(wrapper.emitted('running')).toEqual([[true], [false]])
  wrapper.getComponent(PanelRun).vm.$emit('back'); await flushPromises()
  expect(backend.listPanels).toHaveBeenCalledTimes(2)
  expect(wrapper.findComponent(PanelRun).exists()).toBe(false)
  expect(wrapper.text()).toContain('No panels yet.')
})

it('renders a hostile list question literally without creating markup', async () => {
  const question = '<img src=x onerror="window.hit=1">'
  const wrapper = screen(Panels, fakeBackend({ listPanels: vi.fn().mockResolvedValue([{ ...panelDetail.summary, question }]) })); await flushPromises()
  expect(wrapper.text()).toContain(question)
  expect(wrapper.find('img').exists()).toBe(false)
  expect((window as unknown as { hit?: number }).hit).toBeUndefined()
})

const needsRadio = "Panels need Radio, and Radio isn't running on this computer."
const radioDown = { message: `${needsRadio} To start it, run voice radio install in a terminal.` }
const shown = (wrapper: VueWrapper, text: string) => wrapper.findAll('button').some(item => item.text() === text)

it('offers Start Radio when Radio is down, then reads the list again', async () => {
  const starting = deferred<void>()
  const backend = fakeBackend({ listPanels: vi.fn().mockRejectedValueOnce(radioDown).mockResolvedValue([panelDetail.summary]), radioStart: vi.fn().mockReturnValue(starting.promise) })
  const wrapper = screen(Panels, backend); await flushPromises()
  expect(wrapper.findAll('[role="alert"]').map(alert => alert.text())).toEqual([needsRadio])
  expect(wrapper.text()).not.toContain('terminal')
  expect(wrapper.text()).not.toContain('No panels yet.')
  await action(wrapper, 'Start Radio').trigger('click')
  expect(action(wrapper, 'Starting Radio…').attributes('disabled')).toBeDefined()
  await action(wrapper, 'Starting Radio…').trigger('click')
  expect(backend.radioStart).toHaveBeenCalledExactlyOnceWith()
  expect(backend.listPanels).toHaveBeenCalledTimes(1)
  starting.resolve(); await flushPromises()
  expect(backend.listPanels).toHaveBeenCalledTimes(2)
  expect(wrapper.text()).toContain(panelDetail.summary.question)
  expect(wrapper.text()).not.toContain(needsRadio)
})

it.each([{ error: { message: 'Radio took too long to install, so Voice stopped it. Try again.' }, text: 'Radio took too long to install, so Voice stopped it. Try again.' }, { error: new Error('private detail'), text: "Voice couldn't start Radio. Try again." }])('says why Radio could not start and lets the person try again: $text', async ({ error, text }) => {
  const again = deferred<void>()
  const backend = fakeBackend({ listPanels: vi.fn().mockRejectedValue(radioDown), radioStart: vi.fn().mockRejectedValueOnce(error).mockReturnValue(again.promise) })
  const wrapper = screen(Panels, backend); await flushPromises()
  await action(wrapper, 'Start Radio').trigger('click'); await flushPromises()
  expect(wrapper.text()).toContain(text)
  expect(wrapper.text()).not.toContain('private detail')
  expect(backend.listPanels).toHaveBeenCalledTimes(1)
  await action(wrapper, 'Start Radio').trigger('click')
  expect(wrapper.text()).not.toContain(text)
  again.resolve(); await flushPromises()
  expect(backend.radioStart).toHaveBeenCalledTimes(2)
  expect(backend.listPanels).toHaveBeenCalledTimes(2)
})

it.each(["Radio didn't answer. Try again in a moment.", "Radio isn't running on this computer."])('does not offer Start Radio for another failure: %s', async message => {
  const wrapper = screen(Panels, fakeBackend({ listPanels: vi.fn().mockRejectedValue({ message }) })); await flushPromises()
  expect(wrapper.get('[role="alert"]').text()).toBe(message)
  expect(shown(wrapper, 'Start Radio')).toBe(false)
})

it('lists older panels beside the others, marked, and never says they can carry on', async () => {
  const rows = [{ ...panelDetail.summary, id: 'new', question: 'Which route?', status: 'stopped' }, { ...panelDetail.summary, id: 'old', question: 'Which tool?', status: 'stopped', readOnly: true }]
  const wrapper = screen(Panels, fakeBackend({ listPanels: vi.fn().mockResolvedValue(rows) })); await flushPromises()
  const text = (question: string) => wrapper.findAll('button').find(item => item.text().includes(question))!.text()
  expect(text('Which route?')).toContain('Stopped after round 2. You can carry on from here.')
  expect(text('Which route?')).not.toContain('older Voice')
  expect(text('Which tool?')).toContain('Stopped after round 2.')
  expect(text('Which tool?')).toContain('From an older Voice, so it can only be read.')
  expect(text('Which tool?')).not.toContain('carry on')
})

it('starts no panel once the person has gone back to the list', async () => {
  const starting = deferred<void>()
  const backend = fakeBackend({ convenePanel: vi.fn().mockRejectedValue(radioDown), radioStart: vi.fn().mockReturnValue(starting.promise) })
  const wrapper = screen(Panels, backend); await flushPromises()
  await action(wrapper, 'Ask a new panel').trigger('click')
  wrapper.getComponent(NewPanel).vm.$emit('start', { question: 'Which route?', background: '', kind: 'text', seats: ['pebble', 'quill'], timeBox: null }); await flushPromises()
  await action(wrapper, 'Start Radio').trigger('click')
  await action(wrapper, 'Back to your panels').trigger('click'); await flushPromises()
  starting.resolve(); await flushPromises()
  expect(backend.convenePanel).toHaveBeenCalledTimes(1)
})

it.each([true, false])('keeps waiting in the list for the Radio a panel was starting (starts: %s)', async starts => {
  const starting = deferred<void>()
  const backend = fakeBackend({
    convenePanel: vi.fn().mockRejectedValue(radioDown), radioStart: vi.fn().mockReturnValue(starting.promise),
    listPanels: vi.fn().mockResolvedValueOnce([]).mockRejectedValueOnce(radioDown).mockResolvedValue([panelDetail.summary]),
  })
  const wrapper = screen(Panels, backend); await flushPromises()
  await action(wrapper, 'Ask a new panel').trigger('click')
  wrapper.getComponent(NewPanel).vm.$emit('start', { question: 'Which route?', background: '', kind: 'text', seats: ['pebble', 'quill'], timeBox: null }); await flushPromises()
  await action(wrapper, 'Start Radio').trigger('click')
  await action(wrapper, 'Back to your panels').trigger('click'); await flushPromises()
  expect(action(wrapper, 'Starting Radio…').attributes('disabled')).toBeDefined()
  if (starts) starting.resolve()
  else starting.reject({ message: 'Radio stopped before it finished installing. Try again.' })
  await flushPromises()
  expect(backend.radioStart).toHaveBeenCalledTimes(1)
  expect(backend.listPanels).toHaveBeenCalledTimes(starts ? 3 : 2)
  expect(wrapper.text()).toContain(starts ? panelDetail.summary.question : 'Radio stopped before it finished installing. Try again.')
  expect(shown(wrapper, 'Start Radio')).toBe(!starts)
})

it('reads the list again after a cancelled new panel, when Radio started meanwhile', async () => {
  const starting = deferred<void>()
  const backend = fakeBackend({ listPanels: vi.fn().mockRejectedValueOnce(radioDown).mockResolvedValue([panelDetail.summary]), radioStart: vi.fn().mockReturnValue(starting.promise) })
  const wrapper = screen(Panels, backend); await flushPromises()
  await action(wrapper, 'Start Radio').trigger('click')
  await action(wrapper, 'Ask a new panel').trigger('click')
  starting.resolve(); await flushPromises()
  wrapper.getComponent(NewPanel).vm.$emit('cancel'); await flushPromises()
  expect(wrapper.text()).toContain(panelDetail.summary.question)
  expect(wrapper.text()).not.toContain(needsRadio)
})
