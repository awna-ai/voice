import { flushPromises } from '@vue/test-utils'
import { afterEach, expect, it, vi } from 'vitest'
import { assistant, button, deferred, fakeBackend, screen } from '../test-support'
import type { OtherPanels } from '../types/generated/OtherPanels'
import OtherPanelsScreen from './OtherPanels.vue'

const off: OtherPanels = {
  on: false, dailyTurns: 20, chosen: false, answering: false, turnsToday: 0, lastDay: null,
  askedWhileOff: 0, missedAtLimit: 0, missed: 0, lastMissed: null, problem: null,
}
const on: OtherPanels = { ...off, on: true, chosen: true }
const notice: OtherPanels = { ...off, askedWhileOff: 1 }
function mountPanels(view: OtherPanels = off, overrides: Parameters<typeof fakeBackend>[0] = {}) {
  const backend = fakeBackend({ otherPanels: vi.fn().mockResolvedValue(view), ...overrides })
  return { backend, wrapper: screen(OtherPanelsScreen, backend, { assistant }) }
}
afterEach(() => vi.useRealTimers())

it('reads its assistant on mount and labels the switch with the exact heading and explanation', async () => {
  const { backend, wrapper } = mountPanels()
  await flushPromises()
  expect(backend.otherPanels).toHaveBeenCalledExactlyOnceWith({ slug: 'example' })
  expect(wrapper.get('h3.h4').text()).toBe("Other apps' panels")
  expect(wrapper.get('.form-check.form-switch label').text()).toBe("Answer in other apps' panels")
  expect(wrapper.get('.text-secondary').text()).toBe('Other apps on this computer can ask Example to answer in their panels. Each answer uses your own Claude plan.')
  const field = wrapper.get('input[type="checkbox"]')
  expect(field.element).toHaveProperty('checked', false)
  expect(field.attributes('id')).toContain('example')
  expect(wrapper.get('label').attributes('for')).toBe(field.attributes('id'))
  expect(wrapper.find('input[type="number"]').exists()).toBe(false)
})
it.each([[0, false], [3, true]] as const)('shows usage while off only when turns were used: %i', async (turnsToday, visible) => {
  const { wrapper } = mountPanels({ ...off, turnsToday }); await flushPromises()
  expect(wrapper.text().includes(`${turnsToday} of 20 turns used today.`)).toBe(visible)
})
it('shows the first request notice', async () => {
  const { wrapper } = mountPanels(notice); await flushPromises()
  expect(wrapper.find('.alert-info').exists()).toBe(true)
  expect(wrapper.get('.alert-info p').text()).toBe('Another app asked Example to answer in a panel. Example answers there only if you turn this on.')
  expect(button(wrapper, 'Turn it on').classes()).toContain('btn-primary')
  expect(button(wrapper, 'Keep it off').classes()).toContain('btn-secondary')
})
it.each([['Turn it on', true, true], ['Keep it off', false, true], ['Turn it on', true, false]] as const)('saves the notice choice %s with the saved number, removed=%s', async (label, enabled, removed) => {
  const { backend, wrapper } = mountPanels(notice, { setOtherPanels: vi.fn().mockResolvedValue(removed ? { ...notice, chosen: true, on: enabled } : notice) })
  await flushPromises()
  expect(wrapper.findAll('button').map(item => item.text())).toContain(label)
  document.body.append(wrapper.element)
  try {
    const action = wrapper.get<HTMLButtonElement>(enabled ? '.btn-primary' : '.btn-secondary')
    action.element.focus()
    await action.trigger('click'); await flushPromises()
    expect(document.activeElement).toBe(removed ? wrapper.get('input[type="checkbox"]').element : action.element)
  } finally { wrapper.element.remove() }
  expect(backend.setOtherPanels).toHaveBeenCalledExactlyOnceWith({ slug: 'example', on: enabled, dailyTurns: 20 })
  expect(wrapper.find('.alert-info').exists()).toBe(!removed)
})
it.each([off, { ...on, dailyTurns: 31 }])('switches immediately using the saved number: %j', async view => {
  const { backend, wrapper } = mountPanels(view, { setOtherPanels: vi.fn().mockResolvedValue({ ...view, on: !view.on, chosen: true }) })
  await flushPromises()
  expect(wrapper.find('input[type="checkbox"]').exists()).toBe(true)
  if (view.on) await wrapper.get('input[type="number"]').setValue('79')
  await wrapper.get('input[type="checkbox"]').setValue(!view.on); await flushPromises()
  expect(backend.setOtherPanels).toHaveBeenCalledExactlyOnceWith({ slug: 'example', on: !view.on, dailyTurns: view.dailyTurns })
  expect(wrapper.get('input[type="checkbox"]').element).toHaveProperty('checked', !view.on)
})
it.each([1, 57, 1000])('saves a whole daily number of %i', async dailyTurns => {
  const { backend, wrapper } = mountPanels(on, { setOtherPanels: vi.fn().mockResolvedValue({ ...on, dailyTurns }) })
  await flushPromises()
  expect(wrapper.find('input[type="number"]').exists()).toBe(true)
  const field = wrapper.get('input[type="number"]')
  expect(field.attributes()).toMatchObject({ min: '1', max: '1000', step: '1' })
  expect(field.attributes('id')).toContain('example')
  expect(wrapper.get(`label[for="${field.attributes('id')}"]`).text()).toBe('Most turns a day')
  await field.setValue(String(dailyTurns))
  await button(wrapper, 'Save').trigger('click'); await flushPromises()
  expect(backend.setOtherPanels).toHaveBeenCalledExactlyOnceWith({ slug: 'example', on: true, dailyTurns })
  expect(field.element).toHaveProperty('value', String(dailyTurns))
})
it.each(['', '0', '1001', '1.5', '-1'])('rejects an invalid daily number %s without saving', async value => {
  const { backend, wrapper } = mountPanels(on); await flushPromises()
  expect(wrapper.find('input[type="number"]').exists()).toBe(true)
  await wrapper.get('input[type="number"]').setValue(value)
  expect(button(wrapper, 'Save').attributes('disabled')).toBeDefined()
  expect(wrapper.get('.invalid-feedback').text()).toBe('Choose a whole number from 1 to 1,000.')
  await button(wrapper, 'Save').trigger('click')
  expect(backend.setOtherPanels).not.toHaveBeenCalled()
})
it.each([
  [{ ...on, answering: true }, "Example is answering in another app's panel now."],
  [{ ...on, turnsToday: 3 }, '3 of 20 turns used today.'],
  [{ ...on, turnsToday: 20 }, "Example has used today's 20 turns, so it stays silent in other apps' panels until tomorrow."],
  [{ ...on, turnsToday: 21 }, "Example has used today's 20 turns, so it stays silent in other apps' panels until tomorrow."],
  [{ ...off, lastDay: '2026-12-23' }, 'Last turn: 2026-12-23.'],
  [{ ...on, missedAtLimit: 1 }, "Since Voice was opened, Example missed 1 turn because that day's turns were used up."],
  [{ ...on, missedAtLimit: 2 }, "Since Voice was opened, Example missed 2 turns because that day's turns were used up."],
  [{ ...on, missed: 1, lastMissed: 'The app closed the round.' }, 'Since Voice was opened, Example missed 1 turn for another reason. The last one: The app closed the round.'],
  [{ ...on, missed: 2, lastMissed: 'The app closed the round.' }, 'Since Voice was opened, Example missed 2 turns for another reason. The last one: The app closed the round.'],
  [{ ...off, chosen: true, askedWhileOff: 1 }, 'Since Voice was opened, other apps asked Example for 1 turn while this was off.'],
  [{ ...off, chosen: true, askedWhileOff: 2 }, 'Since Voice was opened, other apps asked Example for 2 turns while this was off.'],
] satisfies [OtherPanels, string][])('shows the live status: %s', async (view, line) => {
  const { wrapper } = mountPanels(view); await flushPromises()
  expect(wrapper.find('[aria-live="polite"]').exists()).toBe(true)
  expect(wrapper.get('[aria-live="polite"]').findAll('p').map(item => item.text())).toContain(line)
})
it('hides statuses that do not apply', async () => {
  const { wrapper } = mountPanels({ ...off, turnsToday: 20, lastDay: '2026-12-23' }); await flushPromises()
  expect(wrapper.text()).toContain('20 of 20 turns used today.')
  expect(wrapper.text()).not.toContain('until tomorrow')
  expect(wrapper.text()).not.toContain('Last turn:')
  expect(wrapper.text()).not.toContain('Since Voice was opened')
  expect(wrapper.text()).not.toContain('now.')
  expect(wrapper.find('.alert-info').exists()).toBe(false)
})
it('renders backend sentences as text only', async () => {
  const markup = '<img src=x onerror="alert(1)">'
  const { wrapper } = mountPanels({ ...on, missed: 1, lastMissed: markup, problem: markup }); await flushPromises()
  expect(wrapper.find('.alert-warning').exists()).toBe(true)
  expect(wrapper.get('.alert-warning').text()).toBe(markup)
  expect(wrapper.text()).toContain(`The last one: ${markup}`)
  expect(wrapper.find('img').exists()).toBe(false)
})
it('polls every five seconds without overwriting a number being typed', async () => {
  vi.useFakeTimers()
  const { backend, wrapper } = mountPanels(on, { otherPanels: vi.fn().mockResolvedValueOnce(on).mockResolvedValue({ ...on, dailyTurns: 30, turnsToday: 4 }) })
  await flushPromises()
  expect(wrapper.find('input[type="number"]').exists()).toBe(true)
  await wrapper.get('input[type="number"]').setValue('87')
  await vi.advanceTimersByTimeAsync(4999)
  expect(backend.otherPanels).toHaveBeenCalledTimes(1)
  await vi.advanceTimersByTimeAsync(1); await flushPromises()
  expect(backend.otherPanels).toHaveBeenCalledTimes(2)
  expect(wrapper.get('input[type="number"]').element).toHaveProperty('value', '87')
  expect(wrapper.text()).toContain('4 of 30 turns used today.')
})
it('refreshes on focus and updates an untouched number', async () => {
  const { backend, wrapper } = mountPanels(on, { otherPanels: vi.fn().mockResolvedValueOnce(on).mockResolvedValue({ ...on, dailyTurns: 40 }) })
  await flushPromises()
  expect(backend.otherPanels).toHaveBeenCalledTimes(1)
  window.dispatchEvent(new Event('focus')); await flushPromises()
  expect(backend.otherPanels).toHaveBeenCalledTimes(2)
  expect(wrapper.get('input[type="number"]').element).toHaveProperty('value', '40')
})
it.each([false, true])('drops a late read after a save began, including failure=%s', async fails => {
  const read = deferred<OtherPanels>()
  const save = deferred<OtherPanels>()
  const { backend, wrapper } = mountPanels(on, { otherPanels: vi.fn().mockResolvedValueOnce(on).mockReturnValueOnce(read.promise), setOtherPanels: vi.fn().mockReturnValue(save.promise) })
  await flushPromises()
  expect(wrapper.find('input[type="checkbox"]').exists()).toBe(true)
  window.dispatchEvent(new Event('focus'))
  await wrapper.get('input[type="checkbox"]').setValue(false)
  expect(backend.setOtherPanels).toHaveBeenCalledExactlyOnceWith({ slug: 'example', on: false, dailyTurns: 20 })
  save.resolve({ ...off, chosen: true }); await flushPromises()
  if (fails) read.reject({ message: 'An old read failed.' })
  else read.resolve({ ...on, turnsToday: 9 })
  await flushPromises()
  expect(wrapper.get('input[type="checkbox"]').element).toHaveProperty('checked', false)
  expect(wrapper.text()).not.toContain('turns used today.')
  expect(wrapper.find('.alert-danger').exists()).toBe(false)
})
it('keeps the shown setting and typed number after a repeat read fails', async () => {
  const { wrapper } = mountPanels({ ...on, turnsToday: 6 }, { otherPanels: vi.fn().mockResolvedValueOnce({ ...on, turnsToday: 6 }).mockRejectedValue(new Error('private detail')) })
  await flushPromises()
  expect(wrapper.find('input[type="number"]').exists()).toBe(true)
  await wrapper.get('input[type="number"]').setValue('62')
  window.dispatchEvent(new Event('focus')); await flushPromises()
  expect(wrapper.text()).toContain('6 of 20 turns used today.')
  expect(wrapper.get('input[type="number"]').element).toHaveProperty('value', '62')
  expect(wrapper.get('.alert-danger').text()).toBe("Voice couldn't read this setting. Try again.")
})
it('stops its timer and focus reads on unmount', async () => {
  vi.useFakeTimers()
  const { backend, wrapper } = mountPanels(); await flushPromises()
  expect(backend.otherPanels).toHaveBeenCalledTimes(1)
  wrapper.unmount()
  window.dispatchEvent(new Event('focus'))
  await vi.advanceTimersByTimeAsync(10000); await flushPromises()
  expect(backend.otherPanels).toHaveBeenCalledTimes(1)
})
it.each([new Error('private detail'), { message: 'The setting is unavailable.' }])('shows a failed read through failureMessage: %j', async failure => {
  const { backend, wrapper } = mountPanels(off, { otherPanels: vi.fn().mockRejectedValue(failure) }); await flushPromises()
  expect(wrapper.find('.alert-danger[role="alert"]').exists()).toBe(true)
  expect(wrapper.get('.alert-danger').text()).toBe(failure instanceof Error ? "Voice couldn't read this setting. Try again." : failure.message)
  expect(backend.setOtherPanels).not.toHaveBeenCalled()
})
it.each([new Error('private detail'), { message: 'There is no space.' }])('shows a failed save through failureMessage and keeps the saved switch: %j', async failure => {
  const { wrapper } = mountPanels(on, { setOtherPanels: vi.fn().mockRejectedValue(failure) }); await flushPromises()
  expect(wrapper.find('input[type="checkbox"]').exists()).toBe(true)
  await wrapper.get('input[type="checkbox"]').setValue(false); await flushPromises()
  expect(wrapper.get('.alert-danger').text()).toBe(failure instanceof Error ? "Voice couldn't save your choice. Try again." : failure.message)
  expect(wrapper.get('input[type="checkbox"]').element).toHaveProperty('checked', true)
})
it('allows only one save at a time and pauses reads until it finishes', async () => {
  const saving = deferred<OtherPanels>()
  const { backend, wrapper } = mountPanels(notice, { setOtherPanels: vi.fn().mockReturnValue(saving.promise) }); await flushPromises()
  expect(wrapper.findAll('button').map(item => item.text())).toContain('Turn it on')
  await button(wrapper, 'Turn it on').trigger('click')
  expect(button(wrapper, 'Keep it off').attributes('disabled')).toBeDefined()
  await button(wrapper, 'Keep it off').trigger('click')
  window.dispatchEvent(new Event('focus')); await flushPromises()
  expect(backend.otherPanels).toHaveBeenCalledTimes(1)
  expect(backend.setOtherPanels).toHaveBeenCalledTimes(1)
  saving.resolve(on); await flushPromises()
})

it.each([
  [{ ...on, turnsToday: 20 }, '20 of 20 turns used today.'],
  [{ ...on, turnsToday: 20 }, "Example has used today's 20 turns"],
  [{ ...on, lastDay: '2001-01-02' }, 'Last turn:'],
] satisfies [OtherPanels, string][])('hides uncertain usage with a problem: %s', async (view, line) => {
  const { wrapper } = mountPanels({ ...view, problem: 'Usage cannot be read.' }); await flushPromises()
  expect(wrapper.text()).not.toContain(line)
})

it('keeps a typed number through switching off and on', async () => {
  const { wrapper } = mountPanels(on, { setOtherPanels: vi.fn()
    .mockResolvedValueOnce({ ...on, on: false }).mockResolvedValueOnce(on) })
  await flushPromises()
  await wrapper.get('input[type="number"]').setValue('79')
  await wrapper.get('input[type="checkbox"]').setValue(false); await flushPromises()
  await wrapper.get('input[type="checkbox"]').setValue(true); await flushPromises()
  expect(wrapper.get('input[type="number"]').element).toHaveProperty('value', '79')
})

it.each(['problem', 'failure'])('places the %s alert just outside the polite region', async kind => {
  const { wrapper } = mountPanels({ ...on, problem: kind === 'problem' ? 'Usage cannot be read.' : null },
    kind === 'failure' ? { otherPanels: vi.fn().mockRejectedValue({ message: 'Try again.' }) } : {})
  await flushPromises()
  const alert = wrapper.get('[role="alert"]').element
  expect(alert.closest('[aria-live]')).toBeNull()
  expect(wrapper.get('[aria-live="polite"]').element.nextElementSibling).toBe(alert)
})
