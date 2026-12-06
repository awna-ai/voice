import { flushPromises } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { reactive } from 'vue'
import { button, deferred, fakeBackend, screen } from '../test-support'
import VoiceApp from '../VoiceApp.vue'
import Flights from './Flights.vue'
import HeldRow from './flights/HeldRow.vue'

const row = { room: 'desk', seq: 12, flight: 'review', action: 'pr.review', repo: 'example/widgets', pr: 42, heldAt: 100, expiresAt: 604900, headMoved: false, summary: 'Reviewed.', comments: 1 }
const detail = { summary: row, body: 'Review body.', lineComments: [{ path: 'src/lib.rs', line: 3, side: 'RIGHT', body: 'A comment.' }] }
const backendWithRow = () => fakeBackend({ flightsHeld: vi.fn().mockResolvedValue([row]), flightsHeldItem: vi.fn().mockResolvedValue(detail) })

it('shows only the not-running sentence and Refresh when Flight is absent', async () => {
  const backend = fakeBackend({ flightsStatus: vi.fn().mockRejectedValue({ message: "Flight isn't running on this computer." }) })
  const wrapper = screen(Flights, backend); await flushPromises()
  expect(wrapper.text()).toBe("Flight isn't running on this computer.Refresh")
  expect(wrapper.findAll('button').map(item => item.text())).toEqual(['Refresh'])
})
it('shows idle, counts, empty held and log, then refreshes all three', async () => {
  const backend = fakeBackend(); const wrapper = screen(Flights, backend); await flushPromises()
  expect(wrapper.text()).toContain('Flight is waiting for requests.')
  expect(wrapper.text()).toContain('0 waiting'); expect(wrapper.text()).toContain('0 held for you')
  expect(wrapper.text()).toContain('Nothing is waiting for your approval.'); expect(wrapper.text()).toContain('No runs yet.')
  await button(wrapper, 'Refresh').trigger('click'); await flushPromises()
  for (const call of [backend.flightsStatus, backend.flightsHeld, backend.flightsRuns]) expect(call).toHaveBeenCalledTimes(2)
})
it('shows running, all held metadata and opens the review and comments', async () => {
  const backend = backendWithRow(); backend.flightsStatus = vi.fn().mockResolvedValue({ running: { room: 'desk', seq: 12, flight: 'review' }, waiting: 2, held: 1, version: '1' })
  backend.flightsHeld = vi.fn().mockResolvedValue([{ ...row, headMoved: true }])
  const wrapper = screen(Flights, backend); await flushPromises()
  for (const text of ['Working on a request in review.', '2 waiting', '1 held for you', 'Review of example/widgets #42', 'Reviewed.', '1 line comments', 'Expires', 'The pull request changed since this was written']) expect(wrapper.text()).toContain(text)
  await button(wrapper, 'Open').trigger('click'); await flushPromises()
  expect(backend.flightsHeldItem).toHaveBeenCalledExactlyOnceWith({ room: 'desk', seq: 12 })
  expect(wrapper.text()).toContain('Review body.'); expect(wrapper.text()).toContain('src/lib.rs:3'); expect(wrapper.text()).toContain('A comment.')
})
it.each(['pr.summarize', 'ci.explain'])('uses plain action and room confirmation for %s', async action => {
  const backend = fakeBackend({ flightsHeld: vi.fn().mockResolvedValue([{ ...row, action }]), flightsHeldItem: vi.fn().mockResolvedValue({ ...detail, summary: { ...row, action } }) }); const wrapper = screen(Flights, backend); await flushPromises()
  expect(wrapper.text()).toContain(action === 'pr.summarize' ? 'Summary of' : 'Checks explained for')
  await button(wrapper, 'Open').trigger('click'); await flushPromises(); await button(wrapper, 'Approve').trigger('click')
  expect(wrapper.text()).toContain('This posts the reply in the room.'); expect(backend.flightsApprove).not.toHaveBeenCalled()
})
it('requires confirmation, allows cancel, sends approve once, disables buttons and rereads', async () => {
  const pending = deferred<{ outcome: 'posted', link: string | null }>(); const backend = backendWithRow(); backend.flightsApprove = vi.fn().mockReturnValue(pending.promise)
  const wrapper = screen(Flights, backend); await flushPromises()
  await button(wrapper, 'Open').trigger('click'); await flushPromises(); await button(wrapper, 'Approve').trigger('click'); expect(backend.flightsApprove).not.toHaveBeenCalled()
  expect(wrapper.text()).toContain('This posts the review on GitHub under your name.')
  await button(wrapper, 'Cancel').trigger('click'); expect(wrapper.text()).not.toContain('This posts the review')
  await button(wrapper, 'Open').trigger('click'); await flushPromises(); await button(wrapper, 'Approve').trigger('click'); await button(wrapper, 'Post it to GitHub').trigger('click')
  expect(backend.flightsApprove).toHaveBeenCalledExactlyOnceWith({ room: 'desk', seq: 12 })
  for (const item of wrapper.findAll('[data-held-row] button')) expect(item.attributes('disabled')).toBeDefined()
  pending.resolve({ outcome: 'posted', link: 'https://example.test/review' }); await flushPromises()
  expect(wrapper.text()).toContain('Posted.'); expect(wrapper.text()).toContain('https://example.test/review'); expect(wrapper.find('a').exists()).toBe(false)
  expect(backend.flightsStatus).toHaveBeenCalledTimes(2); expect(backend.flightsHeld).toHaveBeenCalledTimes(2)
})
it.each([
  ['expired', 'It expired, so Flight dropped it.'],
  ['closed', 'The pull request is closed, so nothing was posted. It stays here until you decline it.'],
  ['headMoved', 'The pull request changed since this was written, so nothing was posted. Decline it, or ask for a new review.'],
])('shows the %s outcome even when the row disappears', async (outcome, sentence) => {
  const backend = backendWithRow(); backend.flightsApprove = vi.fn().mockResolvedValue({ outcome, link: null }); backend.flightsHeld = vi.fn().mockResolvedValueOnce([row]).mockResolvedValue([])
  const wrapper = screen(Flights, backend); await flushPromises(); await button(wrapper, 'Open').trigger('click'); await flushPromises(); await button(wrapper, 'Approve').trigger('click'); await button(wrapper, 'Post it to GitHub').trigger('click'); await flushPromises()
  expect(wrapper.text()).toContain(sentence)
})
it('declines in one step, disables pending buttons and reloads status and held', async () => {
  const pending = deferred<object>(); const backend = backendWithRow(); backend.flightsDecline = vi.fn().mockReturnValue(pending.promise)
  const wrapper = screen(Flights, backend); await flushPromises(); await button(wrapper, 'Decline').trigger('click')
  expect(backend.flightsDecline).toHaveBeenCalledExactlyOnceWith({ room: 'desk', seq: 12 })
  for (const item of wrapper.findAll('[data-held-row] button')) expect(item.attributes('disabled')).toBeDefined()
  pending.resolve({}); await flushPromises(); expect(wrapper.text()).toContain('Declined. Nothing was posted.')
  expect(backend.flightsStatus).toHaveBeenCalledTimes(2); expect(backend.flightsHeld).toHaveBeenCalledTimes(2)
})
it('shows newest runs first with local times, statuses and reasons', async () => {
  const runs = ['started', 'done', 'refused', 'failed'].map((status, index) => ({ room: 'desk', seq: index + 1, flight: `flight-${index}`, started: 100 + index, ended: index ? 200 : null, status, reason: index ? 'A reason.' : null }))
  const wrapper = screen(Flights, fakeBackend({ flightsRuns: vi.fn().mockResolvedValue(runs) })); await flushPromises()
  const text = wrapper.text(); for (const word of ['Running', 'Done', 'Refused by your command', 'Failed', 'still running', 'A reason.', new Date(100000).toLocaleString()]) expect(text).toContain(word)
  expect(text.indexOf('flight-3')).toBeLessThan(text.indexOf('flight-0'))
})
it('renders malicious summary, body, comment, path and link as literal text', async () => {
  const payload = '<img src=x onerror=alert(1)>'; const backend = backendWithRow()
  backend.flightsHeld = vi.fn().mockResolvedValue([{ ...row, summary: payload }]); backend.flightsHeldItem = vi.fn().mockResolvedValue({ ...detail, body: payload, lineComments: [{ path: payload, line: 1, side: 'RIGHT', body: payload }] })
  backend.flightsApprove = vi.fn().mockResolvedValue({ outcome: 'posted', link: payload })
  const wrapper = screen(Flights, backend); await flushPromises(); await button(wrapper, 'Open').trigger('click'); await flushPromises()
  expect(wrapper.text().split(payload).length).toBe(5); expect(wrapper.find('img').exists()).toBe(false)
  await button(wrapper, 'Open').trigger('click'); await flushPromises(); await button(wrapper, 'Approve').trigger('click'); await button(wrapper, 'Post it to GitHub').trigger('click'); await flushPromises()
  expect(wrapper.text()).toContain(payload); expect(wrapper.find('a, img, [src], [href]').exists()).toBe(false)
})
it('opens Flights from the home card after Panels', async () => {
  const wrapper = screen(VoiceApp); await flushPromises()
  expect(wrapper.text()).toContain('See what Flight is doing on this computer, approve the work it holds for you, and read its log.')
  expect(wrapper.text().indexOf('Panels')).toBeLessThan(wrapper.text().indexOf('Flights'))
  await button(wrapper, 'Open Flights').trigger('click'); await flushPromises(); expect(wrapper.findComponent(Flights).exists()).toBe(true)
})

it('shows fixed load failures instead of empty data and never prints native errors', async () => {
  const wrapper = screen(Flights, fakeBackend({ flightsStatus: vi.fn().mockRejectedValue(new Error('/private/socket: refused')) })); await flushPromises()
  expect(wrapper.text()).toContain("Flight didn't answer. Try again in a moment.")
  expect(wrapper.text()).not.toContain('/private/socket'); expect(wrapper.text()).not.toContain('No runs yet.')
})
it('shows a failed detail request and permits retry', async () => {
  const backend = backendWithRow(); backend.flightsHeldItem = vi.fn().mockRejectedValueOnce({ message: 'Flight is busy. Try again in a moment.' }).mockResolvedValue(detail)
  const wrapper = screen(Flights, backend); await flushPromises(); await button(wrapper, 'Open').trigger('click'); await flushPromises()
  expect(wrapper.text()).toContain('Flight is busy. Try again in a moment.')
  await button(wrapper, 'Open').trigger('click'); await flushPromises(); expect(wrapper.text()).toContain('Review body.')
})
it.each(['approve', 'decline'])('refreshes status and held even after a failed %s', async action => {
  const backend = backendWithRow()
  if (action === 'approve') backend.flightsApprove = vi.fn().mockRejectedValue({ message: 'Flight is busy. Try again in a moment.' })
  else backend.flightsDecline = vi.fn().mockRejectedValue({ message: 'Flight is busy. Try again in a moment.' })
  const wrapper = screen(Flights, backend); await flushPromises()
  if (action === 'approve') { await button(wrapper, 'Open').trigger('click'); await flushPromises(); await button(wrapper, 'Approve').trigger('click'); await button(wrapper, 'Post it to GitHub').trigger('click') }
  else await button(wrapper, 'Decline').trigger('click')
  await flushPromises(); expect(wrapper.text()).toContain('Flight is busy. Try again in a moment.')
  expect(backend.flightsStatus).toHaveBeenCalledTimes(2); expect(backend.flightsHeld).toHaveBeenCalledTimes(2)
})
it('disables every row button while its detail is opening', async () => {
  const pending = deferred<typeof detail>(); const backend = backendWithRow(); backend.flightsHeldItem = vi.fn().mockReturnValue(pending.promise)
  const wrapper = screen(Flights, backend); await flushPromises(); await button(wrapper, 'Open').trigger('click')
  for (const item of wrapper.findAll('[data-held-row] button')) expect(item.attributes('disabled')).toBeDefined()
  pending.resolve(detail); await flushPromises()
  for (const item of wrapper.findAll('[data-held-row] button')) expect(item.attributes('disabled')).toBeUndefined()
})
it('does not poll Flight in the background', async () => {
  vi.useFakeTimers()
  try {
    const backend = fakeBackend(); const wrapper = screen(Flights, backend); await flushPromises()
    await vi.advanceTimersByTimeAsync(300000)
    expect(backend.flightsStatus).toHaveBeenCalledTimes(1); expect(backend.flightsHeld).toHaveBeenCalledTimes(1); expect(backend.flightsRuns).toHaveBeenCalledTimes(1)
    wrapper.unmount()
  } finally { vi.useRealTimers() }
})

it('requires a successful Open before approval and keeps the detail above confirmation', async () => {
  const backend = backendWithRow()
  const wrapper = screen(Flights, backend); await flushPromises()
  expect(button(wrapper, 'Approve').attributes('disabled')).toBeDefined()
  expect(wrapper.text()).toContain('Open it first to read what would be posted.')
  await button(wrapper, 'Approve').trigger('click')
  expect(backend.flightsApprove).not.toHaveBeenCalled()
  expect(wrapper.text()).not.toContain('Post it to GitHub')
  backend.flightsHeldItem = vi.fn().mockRejectedValueOnce({ message: 'Flight is busy. Try again in a moment.' }).mockResolvedValue(detail)
  await button(wrapper, 'Open').trigger('click'); await flushPromises()
  expect(button(wrapper, 'Approve').attributes('disabled')).toBeDefined()
  await button(wrapper, 'Open').trigger('click'); await flushPromises()
  expect(button(wrapper, 'Approve').attributes('disabled')).toBeUndefined()
  await button(wrapper, 'Approve').trigger('click')
  const text = wrapper.text()
  expect(text).toContain('Review body.')
  expect(text.indexOf('A comment.')).toBeLessThan(text.indexOf('Post it to GitHub'))
})
it.each(['approve', 'decline'])('keeps a failed %s sentence after the row disappears', async action => {
  const sentence = "That result isn't held any more. Refresh to see what is."
  const backend = backendWithRow()
  backend.flightsHeld = vi.fn().mockResolvedValueOnce([row]).mockResolvedValue([])
  backend.flightsApprove = vi.fn().mockRejectedValue({ message: sentence })
  backend.flightsDecline = vi.fn().mockRejectedValue({ message: sentence })
  const wrapper = screen(Flights, backend); await flushPromises()
  if (action === 'approve') {
    await button(wrapper, 'Open').trigger('click'); await flushPromises()
    await button(wrapper, 'Approve').trigger('click'); await button(wrapper, 'Post it to GitHub').trigger('click')
  } else await button(wrapper, 'Decline').trigger('click')
  await flushPromises()
  expect(wrapper.find('[data-held-row]').exists()).toBe(false)
  expect(wrapper.text()).toContain(sentence)
})
it('clears Posted when Refresh is clicked', async () => {
  const wrapper = screen(Flights, backendWithRow()); await flushPromises()
  await button(wrapper, 'Open').trigger('click'); await flushPromises()
  await button(wrapper, 'Approve').trigger('click'); await button(wrapper, 'Post it to GitHub').trigger('click'); await flushPromises()
  expect(wrapper.text()).toContain('Posted.')
  await button(wrapper, 'Refresh').trigger('click'); await flushPromises()
  expect(wrapper.text()).not.toContain('Posted.')
})
it.each(['open', 'approve', 'decline'])('blocks leaving Flights while %s is pending', async action => {
  const pending = deferred<never>()
  const backend = backendWithRow()
  const wrapper = screen(VoiceApp, backend); await flushPromises()
  await button(wrapper, 'Open Flights').trigger('click'); await flushPromises()
  if (action === 'approve') {
    await button(wrapper, 'Open').trigger('click'); await flushPromises()
    backend.flightsApprove = vi.fn().mockReturnValue(pending.promise)
    await button(wrapper, 'Approve').trigger('click')
  } else if (action === 'open') backend.flightsHeldItem = vi.fn().mockReturnValue(pending.promise)
  else backend.flightsDecline = vi.fn().mockReturnValue(pending.promise)
  await button(wrapper, action === 'approve' ? 'Post it to GitHub' : action === 'open' ? 'Open' : 'Decline').trigger('click')
  expect(button(wrapper, 'Your assistants').attributes('disabled')).toBeDefined()
  expect(wrapper.text()).toContain('Wait for Flight to answer before you leave.')
  await button(wrapper, 'Your assistants').trigger('click')
  expect(wrapper.findComponent(Flights).exists()).toBe(true)
  pending.reject({ message: 'Flight is busy. Try again in a moment.' }); await flushPromises()
  expect(button(wrapper, 'Your assistants').attributes('disabled')).toBeUndefined()
  expect(wrapper.text()).not.toContain('Wait for Flight to answer before you leave.')
})

it.each([false, true])('blocks Refresh and every other row button while approval is pending (other confirming: %s)', async confirming => {
  const pending = deferred<{ outcome: 'posted', link: null }>()
  const backend = backendWithRow()
  backend.flightsHeld = vi.fn().mockResolvedValue([row, { ...row, seq: 13 }])
  backend.flightsHeldItem = vi.fn().mockImplementation(async key => ({ ...detail, summary: { ...row, ...key } }))
  backend.flightsApprove = vi.fn().mockReturnValue(pending.promise)
  const wrapper = screen(Flights, backend); await flushPromises()
  const rows = wrapper.findAllComponents(HeldRow)
  for (const item of rows) {
    await button(item, 'Open').trigger('click'); await flushPromises()
    if (item === rows[0] || confirming) await button(item, 'Approve').trigger('click')
  }
  await button(rows[0]!, 'Post it to GitHub').trigger('click')
  expect(button(wrapper, 'Refresh').attributes('disabled')).toBeDefined()
  for (const item of rows[1]!.findAll('button')) expect(item.attributes('disabled')).toBeDefined()
  pending.resolve({ outcome: 'posted', link: null }); await flushPromises()
})
it('unlocks leaving when a pending row is unmounted and does not finish it twice', async () => {
  const pending = deferred<never>()
  const backend = backendWithRow()
  const held = reactive([row])
  backend.flightsHeld = vi.fn().mockResolvedValue(held)
  backend.flightsHeldItem = vi.fn().mockReturnValue(pending.promise)
  const wrapper = screen(VoiceApp, backend); await flushPromises()
  await button(wrapper, 'Open Flights').trigger('click'); await flushPromises()
  await button(wrapper, 'Open').trigger('click')
  expect(button(wrapper, 'Your assistants').attributes('disabled')).toBeDefined()
  const heldRow = wrapper.findComponent(HeldRow)
  held.splice(0)
  await flushPromises()
  expect(wrapper.findComponent(HeldRow).exists()).toBe(false)
  expect(button(wrapper, 'Your assistants').attributes('disabled')).toBeUndefined()
  expect(wrapper.text()).not.toContain('Wait for Flight to answer before you leave.')
  pending.reject({ message: 'Flight is busy. Try again in a moment.' }); await flushPromises()
  expect(heldRow.emitted('running')).toEqual([[true], [false]])
  expect(heldRow.emitted('changed')).toBeUndefined()
})
it('blocks leaving while the action reread is pending', async () => {
  const pending = deferred<typeof row[]>()
  const backend = backendWithRow()
  backend.flightsHeld = vi.fn().mockResolvedValueOnce([row]).mockReturnValueOnce(pending.promise)
  const wrapper = screen(VoiceApp, backend); await flushPromises()
  await button(wrapper, 'Open Flights').trigger('click'); await flushPromises()
  await button(wrapper, 'Decline').trigger('click'); await flushPromises()
  expect(backend.flightsHeld).toHaveBeenCalledTimes(2)
  expect(button(wrapper, 'Your assistants').attributes('disabled')).toBeDefined()
  expect(wrapper.text()).toContain('Wait for Flight to answer before you leave.')
  pending.resolve([]); await flushPromises()
  expect(button(wrapper, 'Your assistants').attributes('disabled')).toBeUndefined()
  expect(wrapper.text()).not.toContain('Wait for Flight to answer before you leave.')
})

it.each([
  ['approve', false], ['approve', true], ['decline', false], ['decline', true],
])('shows one failed %s alert when removal is %s', async (action, removed) => {
  const sentence = "That result isn't held any more. Refresh to see what is."
  const backend = backendWithRow()
  backend.flightsHeld = vi.fn().mockResolvedValueOnce([row]).mockResolvedValue(removed ? [] : [row])
  backend.flightsApprove = vi.fn().mockRejectedValue({ message: sentence })
  backend.flightsDecline = vi.fn().mockRejectedValue({ message: sentence })
  const wrapper = screen(Flights, backend); await flushPromises()
  if (action === 'approve') {
    await button(wrapper, 'Open').trigger('click'); await flushPromises()
    await button(wrapper, 'Approve').trigger('click'); await button(wrapper, 'Post it to GitHub').trigger('click')
  } else await button(wrapper, 'Decline').trigger('click')
  await flushPromises()
  expect(wrapper.findAll('[data-held-row]')).toHaveLength(removed ? 0 : 1)
  expect(wrapper.text().split(sentence)).toHaveLength(2)
  const alerts = wrapper.findAll('[role="alert"]')
  expect(alerts).toHaveLength(1)
  expect(alerts[0]!.text()).toBe(sentence)
  expect(alerts[0]!.classes()).toContain('alert-danger')
  await button(wrapper, 'Refresh').trigger('click'); await flushPromises()
  expect(wrapper.text()).not.toContain(sentence)
})
it('replaces the last failure with an outcome and the last outcome with a failure', async () => {
  const sentence = 'Flight is busy. Try again in a moment.'
  const backend = backendWithRow()
  backend.flightsDecline = vi.fn().mockRejectedValueOnce({ message: sentence }).mockResolvedValueOnce({}).mockRejectedValueOnce({ message: sentence })
  const wrapper = screen(Flights, backend); await flushPromises()
  await button(wrapper, 'Decline').trigger('click'); await flushPromises()
  expect(wrapper.find('[role="alert"]').text()).toBe(sentence)
  await button(wrapper, 'Decline').trigger('click'); await flushPromises()
  expect(wrapper.text()).toContain('Declined. Nothing was posted.')
  expect(wrapper.text()).not.toContain(sentence)
  await button(wrapper, 'Decline').trigger('click'); await flushPromises()
  expect(wrapper.text()).not.toContain('Declined. Nothing was posted.')
  expect(wrapper.find('[role="alert"]').text()).toBe(sentence)
})
