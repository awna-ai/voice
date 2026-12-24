import { flushPromises, type VueWrapper } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { button, deferred, fakeBackend, panelDetail, screen } from '../../test-support'
import type { ConvenePanelRequest } from '../../types/generated/ConvenePanelRequest'
import type { PanelDetail } from '../../types/generated/PanelDetail'
import type { PanelProgress } from '../../types/generated/PanelProgress'
import type { PanelRan } from '../../types/generated/PanelRan'
import PanelResult from './PanelResult.vue'
import PanelRun from './PanelRun.vue'

const id = 'dl-20261030T120000Z-0a1b2c3d'
const start: ConvenePanelRequest = { question: 'Which path should we take?', background: '', kind: 'text', seats: ['pebble', 'quill'], timeBox: null }
const done: PanelRan = { id, status: 'closed', outcome: 'agreed' }
const fallback = 'The panel stopped before it finished. You can carry on from where it stopped.'
function action(wrapper: VueWrapper, text: string) {
  expect(wrapper.findAll('button').some(item => item.text() === text), `button ${text}`).toBe(true)
  return button(wrapper, text)
}
function detail(status: string, extra: Partial<PanelDetail> = {}): PanelDetail {
  return { ...panelDetail, summary: { ...panelDetail.summary, id, status, round: 2 }, ...extra }
}

it('convenes on mount, shows progress live, reloads the known id and emits running true then false', async () => {
  const call = deferred<PanelRan>()
  let progress!: (value: PanelProgress) => void
  const backend = fakeBackend({ convenePanel: vi.fn().mockImplementation((_request, callback) => { progress = callback; return call.promise }) })
  const wrapper = screen(PanelRun, backend, { id: null, start })
  await flushPromises()
  expect(backend.convenePanel).toHaveBeenCalledWith(start, expect.any(Function))
  expect(wrapper.emitted('running')).toEqual([[true]])
  progress({ id, round: 1, line: 'Pebble is considering the question.' }); await flushPromises()
  expect(wrapper.find('ul[aria-live="polite"]').exists()).toBe(true)
  expect(wrapper.get('ul[aria-live="polite"]').text()).toBe('Pebble is considering the question.')
  progress({ id, round: 2, line: 'Quill answered.' }); await flushPromises()
  expect(wrapper.get('ul[aria-live="polite"]').findAll('li').map(line => line.text())).toEqual(['Pebble is considering the question.', 'Quill answered.'])
  expect(wrapper.text()).toContain('Stopping lets the assistants finish the turns they are on. You can carry on later.')
  expect(action(wrapper, 'Back to your panels').attributes('disabled')).toBeDefined()
  await action(wrapper, 'Back to your panels').trigger('click')
  expect(wrapper.emitted('back')).toBeUndefined()
  call.resolve(done); await flushPromises()
  expect(backend.panel).toHaveBeenCalledExactlyOnceWith({ id })
  expect(wrapper.emitted('running')).toEqual([[true], [false]])
  expect(action(wrapper, 'Back to your panels').attributes('disabled')).toBeUndefined()
  await action(wrapper, 'Back to your panels').trigger('click')
  expect(wrapper.emitted('back')).toEqual([[]])
})

it.each(['before', 'after'] as const)('stops %s the first progress message and displays Stopping…', async timing => {
  const call = deferred<PanelRan>()
  let progress!: (value: PanelProgress) => void
  const backend = fakeBackend({ convenePanel: vi.fn().mockImplementation((_request, callback) => { progress = callback; return call.promise }) })
  const wrapper = screen(PanelRun, backend, { id: null, start }); await flushPromises()
  expect(backend.convenePanel).toHaveBeenCalledTimes(1)
  if (timing === 'after') { progress({ id, round: 1, line: 'The first round.' }); await flushPromises() }
  await action(wrapper, 'Stop for now').trigger('click')
  expect(action(wrapper, 'Stopping…').exists()).toBe(true)
  if (timing === 'before') {
    expect(backend.stopPanel).not.toHaveBeenCalled()
    progress({ id, round: 1, line: 'The first round.' }); await flushPromises()
  }
  expect(backend.stopPanel).toHaveBeenCalledExactlyOnceWith({ id })
  progress({ id, round: 1, line: 'Finishing the turn.' }); await flushPromises()
  expect(backend.stopPanel).toHaveBeenCalledTimes(1)
  call.resolve({ id, status: 'stopped', outcome: null }); await flushPromises()
  expect(wrapper.find('.alert-info').exists()).toBe(true)
  expect(wrapper.get('.alert-info').text()).toBe('Stopped. You can carry on from here.')
  expect(wrapper.find('.alert-danger').exists()).toBe(false)
  expect(backend.panel).toHaveBeenCalledWith({ id })
  expect(wrapper.emitted('running')).toEqual([[true], [false]])
})

it('reloads using the resolved PanelRan id when no progress supplied an id', async () => {
  const backend = fakeBackend()
  const wrapper = screen(PanelRun, backend, { id: null, start }); await flushPromises()
  expect(backend.panel).toHaveBeenCalledExactlyOnceWith({ id })
  expect(wrapper.emitted('running')).toEqual([[true], [false]])
})

it.each([
  { failure: new Error('private detail'), text: "The panel couldn't be asked to stop. Try again." },
  { failure: { message: 'The stop request could not be sent.' }, text: 'The stop request could not be sent.' },
])('retries a rejected stop and keeps its danger alert until the next run: $text', async ({ failure, text }) => {
  const call = deferred<PanelRan>()
  const next = deferred<PanelRan>()
  const backend = fakeBackend({
    panel: vi.fn().mockResolvedValueOnce(detail('stopped')).mockResolvedValue(detail('closed')),
    resumePanel: vi.fn().mockReturnValueOnce(call.promise).mockReturnValueOnce(next.promise),
    stopPanel: vi.fn().mockRejectedValue(failure),
  })
  const wrapper = screen(PanelRun, backend, { id, start: null }); await flushPromises()
  await action(wrapper, 'Carry on').trigger('click'); await flushPromises()
  for (let attempt = 1; attempt <= 2; attempt++) {
    await action(wrapper, 'Stop for now').trigger('click'); await flushPromises()
    expect(wrapper.get('.alert-danger[role="alert"]').text()).toBe(text)
    expect(wrapper.find('.alert-info').exists()).toBe(false)
    expect(wrapper.text()).not.toContain('private detail')
    expect(action(wrapper, 'Stop for now').attributes('disabled')).toBeUndefined()
    expect(backend.stopPanel).toHaveBeenCalledTimes(attempt)
    expect(backend.stopPanel).toHaveBeenLastCalledWith({ id })
    expect(wrapper.emitted('running')).toEqual([[true]])
  }
  call.resolve(done); await flushPromises()
  expect(wrapper.emitted('running')).toEqual([[true], [false]])
  expect(wrapper.get('.alert-danger[role="alert"]').text()).toBe(text)
  await wrapper.get('textarea').setValue('Consider the smaller route.')
  await action(wrapper, 'Reconsider').trigger('click'); await flushPromises()
  expect(wrapper.find('[role="alert"]').exists()).toBe(false)
  next.resolve(done); await flushPromises()
})

it.each([{ error: { message: 'The daily limit was reached.' }, text: 'The daily limit was reached.' }, { error: new Error('private detail'), text: fallback }])('shows a call rejection through failureMessage: $text', async ({ error, text }) => {
  const backend = fakeBackend({ panel: vi.fn().mockResolvedValue(detail('stopped')), resumePanel: vi.fn().mockRejectedValue(error) })
  const wrapper = screen(PanelRun, backend, { id, start: null }); await flushPromises()
  await action(wrapper, 'Carry on').trigger('click'); await flushPromises()
  expect(wrapper.find('.alert-danger').exists()).toBe(true)
  expect(wrapper.get('.alert-danger').text()).toBe(text)
  expect(wrapper.text()).not.toContain('private detail')
  expect(backend.panel).toHaveBeenCalledTimes(2)
  expect(backend.panel).toHaveBeenLastCalledWith({ id })
  expect(wrapper.emitted('running')).toEqual([[true], [false]])
})

it('shows panel loading until its detail arrives', async () => {
  const call = deferred<PanelDetail>()
  const backend = fakeBackend({ panel: vi.fn().mockReturnValue(call.promise) })
  const wrapper = screen(PanelRun, backend, { id, start: null })
  expect(wrapper.text()).toContain('Loading the panel…')
  expect(backend.panel).toHaveBeenCalledWith({ id })
  call.resolve(detail('closed')); await flushPromises()
  expect(wrapper.text()).not.toContain('Loading the panel…')
})

it.each([{ error: { message: 'The panel is missing.' }, text: 'The panel is missing.' }, { error: new Error('private detail'), text: "This panel couldn't be read. Try again." }])('shows a detail read failure through failureMessage: $text', async ({ error, text }) => {
  const wrapper = screen(PanelRun, fakeBackend({ panel: vi.fn().mockRejectedValue(error) }), { id, start: null }); await flushPromises()
  expect(wrapper.text()).toContain(text)
  expect(wrapper.text()).not.toContain('private detail')
})

it('shows the question, seats, status, round distance, withheld findings and failed seats', async () => {
  const loaded = detail('stopped', { seats: ['Pebble', 'Quill'], rounds: [{ round: 2, d: 0.423, withheld: [{ seat: 'Pebble', findings: ['email', 'term'] }], failed: ['Quill', 'Moss'] }] })
  const wrapper = screen(PanelRun, fakeBackend({ panel: vi.fn().mockResolvedValue(loaded) }), { id, start: null }); await flushPromises()
  expect(wrapper.findAll('h1, h2, h3, h4').some(heading => heading.text() === loaded.summary.question)).toBe(true)
  for (const text of ['Stopped after round 2. You can carry on from here.', 'Pebble, Quill', 'Round 2: how far apart they were, 0.42 (0 means they all agree).', "Pebble's post was kept from the others: it had an email address, a private word.", "Couldn't answer this round: Quill, Moss."]) expect(wrapper.text()).toContain(text)
})

const leftOut = '2 of your posts in the room were left out of what the assistants read: they have an email address.'
it("says in one sentence that posts of the person's were left out", async () => {
  const loaded = detail('stopped', { leftOut })
  const wrapper = screen(PanelRun, fakeBackend({ panel: vi.fn().mockResolvedValue(loaded) }), { id, start: null }); await flushPromises()
  expect(wrapper.text().split(leftOut)).toHaveLength(2)
})

it.each([
  leftOut,
  '1 of your posts in the room was left out of what the assistants read: it has an email address.',
])('says what was left out of the whole panel once, whatever the run above said: %s', async live => {
  const backend = fakeBackend({
    panel: vi.fn().mockResolvedValue(detail('stopped', { leftOut })),
    resumePanel: vi.fn().mockImplementation(async (_request, progress) => { progress({ id, round: 3, line: live }); return done }),
  })
  const wrapper = screen(PanelRun, backend, { id, start: null }); await flushPromises()
  await action(wrapper, 'Carry on').trigger('click'); await flushPromises()
  expect(wrapper.get('ul[aria-live="polite"]').text()).toBe(live)
  expect(wrapper.text().split(leftOut)).toHaveLength(2)
})

it.each([{ value: '15m', label: '15 minutes' }, { value: '1h', label: 'An hour' }, { value: 'deadlock', label: 'No limit: until they agree or get stuck' }])('answers the paused time question with $value', async ({ value, label }) => {
  const call = deferred<PanelRan>()
  const backend = fakeBackend({ panel: vi.fn().mockResolvedValue(detail('paused', { asked: true })), resumePanel: vi.fn().mockReturnValue(call.promise) })
  const wrapper = screen(PanelRun, backend, { id, start: null }); await flushPromises()
  expect(wrapper.text()).toContain('How long may they take?')
  for (const choice of ['15 minutes', 'An hour', 'No limit: until they agree or get stuck']) expect(action(wrapper, choice).exists()).toBe(true)
  expect(wrapper.findAll('button').some(item => item.text() === 'Ask me after five minutes')).toBe(false)
  await action(wrapper, label).trigger('click')
  expect(backend.resumePanel).toHaveBeenCalledWith({ id, steer: null, timeBox: value }, expect.any(Function))
  expect(wrapper.emitted('running')).toEqual([[true]])
  call.resolve(done); await flushPromises()
  expect(backend.panel).toHaveBeenCalledTimes(2)
  expect(wrapper.emitted('running')).toEqual([[true], [false]])
})

it('does not offer the time choices when paused without an asked time question', async () => {
  const backend = fakeBackend({ panel: vi.fn().mockResolvedValue(detail('paused', { asked: false })) })
  const wrapper = screen(PanelRun, backend, { id, start: null }); await flushPromises()
  expect(backend.panel).toHaveBeenCalledWith({ id })
  expect(wrapper.text()).toContain('Waiting for you: how long may they take?')
  expect(wrapper.findAll('button').some(item => item.text() === '15 minutes')).toBe(false)
})

it.each(['stopped', 'failed', 'running'])('carries on a saved %s panel', async status => {
  const backend = fakeBackend({ panel: vi.fn().mockResolvedValue(detail(status)) })
  const wrapper = screen(PanelRun, backend, { id, start: null }); await flushPromises()
  await action(wrapper, 'Carry on').trigger('click'); await flushPromises()
  expect(backend.resumePanel).toHaveBeenCalledWith({ id, steer: null, timeBox: null }, expect.any(Function))
  expect(backend.convenePanel).not.toHaveBeenCalled()
})

it('shows the closed result and reconsiders only a nonempty trimmed steer', async () => {
  const loaded = detail('closed')
  const backend = fakeBackend({ panel: vi.fn().mockResolvedValue(loaded) })
  const wrapper = screen(PanelRun, backend, { id, start: null }); await flushPromises()
  expect(wrapper.findComponent(PanelResult).exists()).toBe(true)
  expect(wrapper.getComponent(PanelResult).props('result')).toEqual(loaded.result)
  expect(wrapper.text()).toContain('Ask them to reconsider')
  expect(wrapper.text()).toContain('What should they think about again?')
  expect(action(wrapper, 'Reconsider').attributes('disabled')).toBeDefined()
  expect(wrapper.find('textarea').exists()).toBe(true)
  await wrapper.get('textarea').setValue('   ')
  expect(action(wrapper, 'Reconsider').attributes('disabled')).toBeDefined()
  await wrapper.get('textarea').setValue('  Consider the smaller route.  ')
  expect(action(wrapper, 'Reconsider').attributes('disabled')).toBeUndefined()
  await action(wrapper, 'Reconsider').trigger('click'); await flushPromises()
  expect(backend.resumePanel).toHaveBeenCalledWith({ id, steer: 'Consider the smaller route.', timeBox: null }, expect.any(Function))
})

it('hides the saved status during reconsideration while keeping detail and live progress visible until reload', async () => {
  const call = deferred<PanelRan>()
  const reload = deferred<PanelDetail>()
  let progress!: (value: PanelProgress) => void
  const loaded = detail('closed', { seats: ['Pebble', 'Quill'], rounds: [{ round: 2, d: 0.42, withheld: [], failed: [] }] })
  const backend = fakeBackend({
    panel: vi.fn().mockResolvedValueOnce(loaded).mockReturnValueOnce(reload.promise),
    resumePanel: vi.fn().mockImplementation((_request, callback) => { progress = callback; return call.promise }),
  })
  const wrapper = screen(PanelRun, backend, { id, start: null }); await flushPromises()
  expect(wrapper.text()).toContain('Finished after round 2.')
  await wrapper.get('textarea').setValue('Consider the smaller route.')
  await action(wrapper, 'Reconsider').trigger('click'); await flushPromises()
  progress({ id, round: 3, line: 'Pebble is reconsidering in round 3.' }); await flushPromises()
  expect(wrapper.text()).not.toContain('Finished after round 2.')
  expect(wrapper.get('h2').text()).toBe(loaded.summary.question)
  expect(wrapper.text()).toContain('Pebble, Quill')
  expect(wrapper.text()).toContain('Round 2: how far apart they were, 0.42 (0 means they all agree).')
  expect(wrapper.get('ul[aria-live="polite"]').text()).toBe('Pebble is reconsidering in round 3.')
  call.resolve(done); await flushPromises()
  expect(backend.panel).toHaveBeenCalledTimes(2)
  expect(wrapper.text()).not.toContain('Finished after round 2.')
  expect(wrapper.emitted('running')).toEqual([[true]])
  reload.resolve(detail('closed', { summary: { ...loaded.summary, round: 3 } })); await flushPromises()
  expect(wrapper.text()).toContain('Finished after round 3.')
  expect(wrapper.emitted('running')).toEqual([[true], [false]])
})

it('renders hostile question, progress and withheld seat names literally without making elements', async () => {
  const question = '<img src=x onerror="window.hit=1">'
  const line = '<script>window.hit=1</script>'
  const seat = '<a href="https://example.com">Pebble</a>'
  const call = deferred<PanelRan>()
  const loaded = detail('stopped', { summary: { ...panelDetail.summary, question }, rounds: [{ round: 1, d: 0.42, withheld: [{ seat, findings: ['email'] }], failed: [] }] })
  const backend = fakeBackend({ convenePanel: vi.fn().mockImplementation((_request, progress) => { progress({ id, round: 1, line }); return call.promise }), panel: vi.fn().mockResolvedValue(loaded) })
  const wrapper = screen(PanelRun, backend, { id: null, start }); await flushPromises()
  expect(wrapper.text()).toContain(line)
  expect(wrapper.find('script').exists()).toBe(false)
  call.resolve(done); await flushPromises()
  expect(wrapper.text()).toContain(question)
  expect(wrapper.text()).toContain(`${seat}'s post was kept from the others: it had an email address.`)
  expect(wrapper.find('img, script, a').exists()).toBe(false)
  expect((window as unknown as { hit?: number }).hit).toBeUndefined()
})

it('shows a real rejection after Stop as danger', async () => {
  const call = deferred<PanelRan>()
  const backend = fakeBackend({ panel: vi.fn().mockResolvedValue(detail('stopped')), resumePanel: vi.fn().mockReturnValue(call.promise) })
  const wrapper = screen(PanelRun, backend, { id, start: null }); await flushPromises()
  await action(wrapper, 'Carry on').trigger('click')
  await action(wrapper, 'Stop for now').trigger('click')
  call.reject({ message: 'Pebble: This assistant is already working.' }); await flushPromises()
  expect(wrapper.find('.alert-danger').exists()).toBe(true)
  expect(wrapper.get('.alert-danger').text()).toBe('Pebble: This assistant is already working.')
  expect(wrapper.find('.alert-info').exists()).toBe(false)
})

it.each([false, true])('uses resolved status for the stopped notice with Stop pressed=%s', async pressed => {
  const call = deferred<PanelRan>()
  const backend = fakeBackend({ panel: vi.fn().mockResolvedValue(detail('closed')), resumePanel: vi.fn().mockReturnValue(call.promise) })
  const wrapper = screen(PanelRun, backend, { id, start: null }); await flushPromises()
  await wrapper.get('textarea').setValue('Consider another route.')
  await action(wrapper, 'Reconsider').trigger('click')
  if (pressed) await action(wrapper, 'Stop for now').trigger('click')
  call.resolve(pressed ? done : { id, status: 'stopped', outcome: null }); await flushPromises()
  expect(wrapper.find('.alert-info').exists()).toBe(!pressed)
  if (pressed) {
    expect(wrapper.text()).not.toContain('Stopped. You can carry on from here.')
    expect(wrapper.findComponent(PanelResult).exists()).toBe(true)
  } else expect(wrapper.get('.alert-info').text()).toBe('Stopped. You can carry on from here.')
})

it('stops a saved running panel and reloads after the stop completes', async () => {
  const stop = deferred<void>()
  const reload = deferred<PanelDetail>()
  const backend = fakeBackend({ panel: vi.fn().mockResolvedValueOnce(detail('running')).mockReturnValueOnce(reload.promise), stopPanel: vi.fn().mockReturnValue(stop.promise) })
  const wrapper = screen(PanelRun, backend, { id, start: null }); await flushPromises()
  expect(action(wrapper, 'Stop for now').classes()).toContain('btn-outline-danger')
  expect(action(wrapper, 'Carry on').exists()).toBe(true)
  expect(wrapper.text()).toContain('If this panel is still running somewhere, stop it first, then carry on.')
  await action(wrapper, 'Stop for now').trigger('click')
  expect(backend.stopPanel).toHaveBeenCalledExactlyOnceWith({ id })
  expect(action(wrapper, 'Stopping…').attributes('disabled')).toBeDefined()
  expect(backend.panel).toHaveBeenCalledTimes(1)
  stop.resolve(); await flushPromises()
  expect(backend.panel).toHaveBeenCalledTimes(2)
  expect(backend.panel).toHaveBeenLastCalledWith({ id })
  expect(action(wrapper, 'Stopping…').attributes('disabled')).toBeDefined()
  reload.resolve(detail('stopped')); await flushPromises()
  expect(wrapper.findAll('button').some(item => item.text() === 'Stop for now')).toBe(false)
  expect(wrapper.text()).not.toContain('If this panel is still running somewhere, stop it first, then carry on.')
  expect(backend.resumePanel).not.toHaveBeenCalled()
})

it.each([
  { failure: { message: 'The stop request could not be sent.' }, text: 'The stop request could not be sent.' },
  { failure: new Error('private detail'), text: "The panel couldn't be asked to stop. Try again." },
])('shows a saved running panel stop failure and allows retry: $text', async ({ failure, text }) => {
  const backend = fakeBackend({ panel: vi.fn().mockResolvedValue(detail('running')), stopPanel: vi.fn().mockRejectedValue(failure) })
  const wrapper = screen(PanelRun, backend, { id, start: null }); await flushPromises()
  for (let attempt = 1; attempt <= 2; attempt++) {
    await action(wrapper, 'Stop for now').trigger('click'); await flushPromises()
    expect(wrapper.get('.alert-danger').text()).toBe(text)
    expect(wrapper.text()).not.toContain('private detail')
    expect(action(wrapper, 'Stop for now').attributes('disabled')).toBeUndefined()
    expect(backend.stopPanel).toHaveBeenCalledTimes(attempt)
  }
})

it('carries on a paused panel after its time answer was already saved', async () => {
  const backend = fakeBackend({ panel: vi.fn().mockResolvedValue(detail('paused', { asked: false })) })
  const wrapper = screen(PanelRun, backend, { id, start: null }); await flushPromises()
  await action(wrapper, 'Carry on').trigger('click'); await flushPromises()
  expect(backend.resumePanel).toHaveBeenCalledExactlyOnceWith({ id, steer: null, timeBox: null }, expect.any(Function))
})

it.each(['Stop for now', 'Carry on'])('explains a saved panel still running after stop and clears the notice when %s starts', async next => {
  const pending = deferred<never>()
  const backend = fakeBackend({
    panel: vi.fn().mockResolvedValue(detail('running')),
    stopPanel: vi.fn().mockResolvedValueOnce(undefined).mockReturnValueOnce(pending.promise),
    resumePanel: vi.fn().mockReturnValue(pending.promise),
  })
  const wrapper = screen(PanelRun, backend, { id, start: null }); await flushPromises()
  expect(wrapper.find('.alert-info').exists()).toBe(false)
  await action(wrapper, 'Stop for now').trigger('click'); await flushPromises()
  expect(backend.stopPanel).toHaveBeenCalledExactlyOnceWith({ id })
  expect(backend.panel).toHaveBeenCalledTimes(2)
  expect(wrapper.find('.alert-info').exists()).toBe(true)
  expect(wrapper.get('.alert-info').attributes('role')).toBe('alert')
  expect(wrapper.get('.alert-info').text()).toBe('Asked it to stop. If it is running in this app, it stops after the turns it is on.')
  expect(wrapper.find('.alert-danger').exists()).toBe(false)
  await action(wrapper, next).trigger('click'); await flushPromises()
  expect(wrapper.find('.alert-info').exists()).toBe(false)
  expect(wrapper.text()).not.toContain('Asked it to stop.')
})

it('does not claim a saved panel is still running when the reload fails', async () => {
  const backend = fakeBackend({ panel: vi.fn().mockResolvedValueOnce(detail('running')).mockRejectedValueOnce(new Error('private detail')) })
  const wrapper = screen(PanelRun, backend, { id, start: null }); await flushPromises()
  await action(wrapper, 'Stop for now').trigger('click'); await flushPromises()
  expect(wrapper.get('.alert-danger').text()).toBe("This panel couldn't be read. Try again.")
  expect(wrapper.find('.alert-info').exists()).toBe(false)
})

it('says how a finished panel with no result ended', async () => {
  const loaded = detail('closed', { result: null })
  loaded.summary.outcome = 'time_box'
  const wrapper = screen(PanelRun, fakeBackend({ panel: vi.fn().mockResolvedValue(loaded) }), { id, start: null }); await flushPromises()
  expect(wrapper.findComponent(PanelResult).exists()).toBe(false)
  expect(wrapper.text()).toContain('Time ran out before they agreed.')
})

const needsRadio = "Panels need Radio, and Radio isn't running on this computer."
const radioDown = { message: `${needsRadio} To start it, run voice radio install in a terminal.` }
const onlyRead = 'This panel is from an older Voice, so it can only be read. To ask again, start a new panel.'
const buttons = (wrapper: VueWrapper) => wrapper.findAll('button').map(item => item.text())
const alerts = (wrapper: VueWrapper) => wrapper.findAll('[role="alert"]').map(alert => alert.text())

it('starts Radio for a panel that could not open, then asks the same question again', async () => {
  const backend = fakeBackend({ convenePanel: vi.fn().mockRejectedValueOnce(radioDown).mockResolvedValue(done) })
  const wrapper = screen(PanelRun, backend, { id: null, start }); await flushPromises()
  expect(alerts(wrapper)).toEqual([needsRadio])
  expect(wrapper.text()).not.toContain('terminal')
  expect(wrapper.text()).toContain('Once Radio is running, Voice asks your question.')
  expect(backend.panel).not.toHaveBeenCalled()
  await action(wrapper, 'Start Radio').trigger('click'); await flushPromises()
  expect(backend.radioStart).toHaveBeenCalledExactlyOnceWith()
  expect(backend.convenePanel).toHaveBeenCalledTimes(2)
  expect(backend.convenePanel).toHaveBeenLastCalledWith(start, expect.any(Function))
  expect(backend.panel).toHaveBeenCalledExactlyOnceWith({ id })
  expect(alerts(wrapper)).toEqual([])
  expect(wrapper.findComponent(PanelResult).exists()).toBe(true)
  expect(wrapper.emitted('running')).toEqual([[true], [false], [true], [false]])
})

it('starts Radio for a saved panel that could not be read, then reads it', async () => {
  const backend = fakeBackend({ panel: vi.fn().mockRejectedValueOnce(radioDown).mockResolvedValue(detail('stopped')) })
  const wrapper = screen(PanelRun, backend, { id, start: null }); await flushPromises()
  expect(alerts(wrapper)).toEqual([needsRadio])
  expect(wrapper.text()).not.toContain('Voice asks your question')
  await action(wrapper, 'Start Radio').trigger('click'); await flushPromises()
  expect(backend.panel).toHaveBeenCalledTimes(2)
  expect(alerts(wrapper)).toEqual([])
  expect(buttons(wrapper)).toContain('Carry on')
  expect(backend.resumePanel).not.toHaveBeenCalled()
  expect(backend.convenePanel).not.toHaveBeenCalled()
})

it('says once that Radio stopped during a run, keeps the direction, and leaves carrying on to the person', async () => {
  const backend = fakeBackend({
    panel: vi.fn().mockResolvedValueOnce(detail('closed')).mockRejectedValueOnce(radioDown).mockResolvedValue(detail('closed')),
    resumePanel: vi.fn().mockRejectedValue(radioDown),
  })
  const wrapper = screen(PanelRun, backend, { id, start: null }); await flushPromises()
  await wrapper.get('textarea').setValue('Consider the smaller route.')
  await action(wrapper, 'Reconsider').trigger('click'); await flushPromises()
  expect(alerts(wrapper)).toEqual([needsRadio])
  await action(wrapper, 'Start Radio').trigger('click'); await flushPromises()
  expect(alerts(wrapper)).toEqual([])
  expect(backend.panel).toHaveBeenCalledTimes(3)
  expect(backend.resumePanel).toHaveBeenCalledTimes(1)
  expect(wrapper.get('textarea').element.value).toBe('Consider the smaller route.')
})

it('reads a panel again, and asks nothing twice, when its first run lost Radio halfway', async () => {
  const backend = fakeBackend({
    convenePanel: vi.fn().mockImplementation((_request, progress) => { progress({ id, round: 1, line: 'Round 1 is done.' }); return Promise.reject(radioDown) }),
    panel: vi.fn().mockRejectedValueOnce(radioDown).mockResolvedValue(detail('failed')),
  })
  const wrapper = screen(PanelRun, backend, { id: null, start }); await flushPromises()
  await action(wrapper, 'Start Radio').trigger('click'); await flushPromises()
  expect(backend.convenePanel).toHaveBeenCalledTimes(1)
  expect(backend.panel).toHaveBeenCalledTimes(2)
  expect(buttons(wrapper)).toContain('Carry on')
})

it('keeps another failure beside its own words, with no Start Radio', async () => {
  const backend = fakeBackend({ convenePanel: vi.fn().mockRejectedValue({ message: "Radio didn't answer. Try again in a moment." }) })
  const wrapper = screen(PanelRun, backend, { id: null, start }); await flushPromises()
  expect(alerts(wrapper)).toEqual(["Radio didn't answer. Try again in a moment."])
  expect(buttons(wrapper)).toEqual(['Back to your panels'])
})

it.each([
  { status: 'running', says: 'Stopped after round 2.' },
  { status: 'stopped', says: 'Stopped after round 2.' },
  { status: 'paused', says: 'Stopped after round 2.' },
  { status: 'failed', says: 'It stopped on a problem after round 2.' },
  { status: 'closed', says: 'Finished after round 2.' },
])('opens an older $status panel to read only', async ({ status, says }) => {
  const loaded = detail(status, { asked: true, seats: ['Pebble', 'Quill'], result: status === 'closed' ? panelDetail.result : null, rounds: [{ round: 1, d: 0.42, withheld: [], failed: [] }] })
  loaded.summary.readOnly = true
  const wrapper = screen(PanelRun, fakeBackend({ panel: vi.fn().mockResolvedValue(loaded) }), { id, start: null }); await flushPromises()
  expect(buttons(wrapper)).toEqual(['Back to your panels'])
  expect(wrapper.find('textarea').exists()).toBe(false)
  for (const text of [onlyRead, says, loaded.summary.question, 'Pebble, Quill', 'Round 1:']) expect(wrapper.text()).toContain(text)
  for (const text of ['carry on', 'try again', 'How long may they take?', 'reconsider']) expect(wrapper.text().toLowerCase()).not.toContain(text.toLowerCase())
  expect(wrapper.findComponent(PanelResult).exists()).toBe(status === 'closed')
})

it('does not call a newer panel older', async () => {
  const wrapper = screen(PanelRun, fakeBackend({ panel: vi.fn().mockResolvedValue(detail('closed')) }), { id, start: null }); await flushPromises()
  expect(wrapper.text()).not.toContain(onlyRead)
})

it('stops saying Radio is down once a run goes, when Radio came back by itself', async () => {
  const running = deferred<PanelRan>()
  const backend = fakeBackend({
    panel: vi.fn().mockResolvedValueOnce(detail('stopped')).mockRejectedValueOnce(radioDown).mockResolvedValue(detail('closed')),
    resumePanel: vi.fn().mockRejectedValueOnce(radioDown).mockReturnValue(running.promise),
  })
  const wrapper = screen(PanelRun, backend, { id, start: null }); await flushPromises()
  await action(wrapper, 'Carry on').trigger('click'); await flushPromises()
  expect(alerts(wrapper)).toEqual([needsRadio])
  await action(wrapper, 'Carry on').trigger('click'); await flushPromises()
  expect(alerts(wrapper)).toEqual([])
  expect(buttons(wrapper)).toEqual(['Stop for now', 'Back to your panels'])
  running.resolve(done); await flushPromises()
})
