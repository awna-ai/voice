import { flushPromises } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { assistant, button, deferred, fakeBackend, screen } from '../test-support'
import ConnectClaude from './ConnectClaude.vue'
import ProviderChoice from './connect/ProviderChoice.vue'
import type { ProviderSetting } from '../types/generated/ProviderSetting'
import type { ClaudeStatus } from '../types/generated/ClaudeStatus'

it('announces checking and shows ready with its note', async () => {
  const wrapper = screen(ConnectClaude, fakeBackend({ claudeCheck: vi.fn().mockResolvedValue({ ready: true, subscription: false, message: 'Ready.', note: 'API key is set.', canSignIn: false, canSignInWithSubscription: false, consoleTakesKey: false }) }), { assistant })
  expect(wrapper.text()).toContain('Reading which AI this assistant uses…')
  await flushPromises()
  expect(wrapper.get('.alert-success').text()).toBe('Ready.')
  expect(wrapper.get('.text-secondary').text()).toBe('API key is set.')
  await button(wrapper, 'Next: your history').trigger('click')
  expect(wrapper.emitted('next')).toEqual([[]])
})
it('shows not-ready text without links and checks again', async () => {
  const pending = deferred<ClaudeStatus>()
  const backend = fakeBackend({ claudeCheck: vi.fn().mockResolvedValueOnce({ ready: false, subscription: false, message: 'Visit https://example.test/setup <a>setup</a>', note: null, canSignIn: false, canSignInWithSubscription: false, consoleTakesKey: false }).mockReturnValueOnce(pending.promise) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  expect(wrapper.get('.alert-warning').text()).toBe('Visit https://example.test/setup <a>setup</a>')
  expect(wrapper.find('a').exists()).toBe(false)
  await button(wrapper, 'Check again').trigger('click')
  expect(wrapper.get('[role="status"]').text()).toBe('Checking Claude Code…')
  expect(backend.claudeCheck).toHaveBeenCalledTimes(2)
  pending.resolve({ ready: true, subscription: false, message: 'Ready.', note: null, canSignIn: false, canSignInWithSubscription: false, consoleTakesKey: false })
  await flushPromises()
  expect(wrapper.get('.alert-success').text()).toBe('Ready.')
})
it('shows the safe bridge rejection and retry', async () => {
  const wrapper = screen(ConnectClaude, fakeBackend({ claudeCheck: vi.fn().mockRejectedValue(new Error('private detail')) }), { assistant })
  await flushPromises()
  expect(wrapper.get('.alert-warning').text()).toBe("Voice couldn't check Claude Code. Close it and open it again.")
  expect(button(wrapper, 'Check again').text()).toBe('Check again')
  expect(wrapper.find('a').exists()).toBe(false)
})

it('loads the dollar limits even when Claude Code is not ready, and saves unchanged defaults', async () => {
  const backend = fakeBackend({ claudeCheck: vi.fn().mockResolvedValue({ ready: false, subscription: false, message: 'Not ready.', note: null, canSignIn: false, canSignInWithSubscription: false, consoleTakesKey: false }), spendingLimit: vi.fn().mockResolvedValue({ dailyUsd: 50, callUsd: 5 }) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  expect(backend.spendingLimit).toHaveBeenCalledExactlyOnceWith({ slug: assistant.slug })
  expect(wrapper.get<HTMLInputElement>('#limit-day').element.value).toBe('50.00')
  expect(wrapper.get<HTMLInputElement>('#limit-step').element.value).toBe('5.00')
  expect(button(wrapper, 'Save the limit').attributes('disabled')).toBeUndefined()
  await button(wrapper, 'Save the limit').trigger('click')
  expect(backend.setSpendingLimit).toHaveBeenCalledExactlyOnceWith({ slug: assistant.slug, dailyUsd: 50, callUsd: 5 })
})
it('saves dollars and shows the answered amounts', async () => {
  const backend = fakeBackend({ setSpendingLimit: vi.fn().mockResolvedValue({ dailyUsd: 20, callUsd: 2.5 }) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  await wrapper.get('#limit-day').setValue('20')
  await wrapper.get('#limit-step').setValue('2.5')
  await button(wrapper, 'Save the limit').trigger('click')
  await flushPromises()
  expect(backend.setSpendingLimit).toHaveBeenCalledExactlyOnceWith({ slug: assistant.slug, dailyUsd: 20, callUsd: 2.5 })
  expect(wrapper.get('[role="status"]').text()).toBe('Saved. Voice stops for the day at about $20.00, and one step may use at most $2.50.')
  expect(wrapper.get<HTMLInputElement>('#limit-day').element.value).toBe('20.00')
  expect(wrapper.get<HTMLInputElement>('#limit-step').element.value).toBe('2.50')
  expect(button(wrapper, 'Save the limit').attributes('disabled')).toBeUndefined()
})
it.each(['abc', '1e2', '1.234', '-1', '.50', '$$20'])('rejects an invalid dollar amount %s before sending', async amount => {
  const backend = fakeBackend()
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  await wrapper.get('#limit-day').setValue(amount)
  expect(button(wrapper, 'Save the limit').attributes('disabled')).toBeDefined()
  expect(wrapper.get('#limit-day').attributes('aria-invalid')).toBe('true')
  expect(wrapper.get('#limit-day-problem').text()).toBe('Enter an amount like 50.00, or 0 for no limit.')
  await button(wrapper, 'Save the limit').trigger('click')
  expect(backend.setSpendingLimit).not.toHaveBeenCalled()
})
it('accepts surrounding whitespace and one leading dollar sign', async () => {
  const backend = fakeBackend()
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  await wrapper.get('#limit-day').setValue(' $20 ')
  await wrapper.get('#limit-step').setValue('$2.50')
  await button(wrapper, 'Save the limit').trigger('click')
  expect(backend.setSpendingLimit).toHaveBeenCalledExactlyOnceWith({ slug: assistant.slug, dailyUsd: 20, callUsd: 2.5 })
})
it('shows a rejected save message and allows another save', async () => {
  const backend = fakeBackend({ setSpendingLimit: vi.fn().mockRejectedValue({ message: 'A build is running.' }) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  await wrapper.get('#limit-day').setValue('20')
  await button(wrapper, 'Save the limit').trigger('click')
  await flushPromises()
  expect(wrapper.get('.alert-danger').text()).toBe('A build is running.')
  expect(button(wrapper, 'Save the limit').attributes('disabled')).toBeUndefined()
})
it('hides the fields and save button when loading the limit fails', async () => {
  const wrapper = screen(ConnectClaude, fakeBackend({ spendingLimit: vi.fn().mockRejectedValue({ message: 'The saved limit cannot be read.' }) }), { assistant })
  await flushPromises()
  expect(wrapper.get('.alert-danger').text()).toBe('The saved limit cannot be read.')
  expect(wrapper.find('#limit-day').exists()).toBe(false)
  expect(wrapper.find('#limit-step').exists()).toBe(false)
  expect(wrapper.findAll('button').some(item => item.text() === 'Save the limit')).toBe(false)
})
it('says the limit could not be read when loading fails without a message', async () => {
  const wrapper = screen(ConnectClaude, fakeBackend({ spendingLimit: vi.fn().mockRejectedValue(new Error('private detail')) }), { assistant })
  await flushPromises()
  expect(wrapper.get('.alert-danger').text()).toBe("Voice couldn't read the limit. Close it and open it again.")
})
it('disables save while saving', async () => {
  const pending = deferred<{ dailyUsd: number; callUsd: number }>()
  const wrapper = screen(ConnectClaude, fakeBackend({ setSpendingLimit: vi.fn().mockReturnValue(pending.promise) }), { assistant })
  await flushPromises()
  await wrapper.get('#limit-day').setValue('20')
  await button(wrapper, 'Save the limit').trigger('click')
  expect(button(wrapper, 'Save the limit').attributes('disabled')).toBeDefined()
  pending.resolve({ dailyUsd: 20, callUsd: 5 })
  await flushPromises()
})

it('rejects a 310-digit dollar amount before sending', async () => {
  const backend = fakeBackend()
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  await wrapper.get('#limit-day').setValue('9'.repeat(310))
  expect(button(wrapper, 'Save the limit').attributes('disabled')).toBeDefined()
  expect(wrapper.get('#limit-day').attributes('aria-invalid')).toBe('true')
  expect(wrapper.get('#limit-day-problem').text()).toBe('Enter an amount like 50.00, or 0 for no limit.')
  await button(wrapper, 'Save the limit').trigger('click')
  expect(backend.setSpendingLimit).not.toHaveBeenCalled()
})
it('keeps save enabled for unchanged amounts without decimal places', async () => {
  const backend = fakeBackend()
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  await wrapper.get('#limit-day').setValue('50')
  await wrapper.get('#limit-step').setValue('5')
  expect(button(wrapper, 'Save the limit').attributes('disabled')).toBeUndefined()
  expect(backend.setSpendingLimit).not.toHaveBeenCalled()
})

it('explains the account, daily use and provider choice while checking and after loading', async () => {
  const check = deferred<ClaudeStatus>()
  const wrapper = screen(ConnectClaude, fakeBackend({ claudeCheck: vi.fn().mockReturnValue(check.promise) }), { assistant })
  await flushPromises()
  const card = wrapper.findAll('.card')[1]!
  expect(card.text()).toContain('Voice works through your own Claude Code, signed in with your own Anthropic Console account, which is billed for what it uses.')
  expect(card.text()).toContain('It checks that now, and you set how much it may use in a day.')
  const explanation = "Voice never sees your password: you sign in on Anthropic's own page. Its sign-in is separate from the Claude app and from the Claude Code you use yourself."
  expect(card.get('p.text-secondary.mt-3.mb-0').text()).toBe(explanation)
  expect(card.text()).toContain("Voice never sees your password: you sign in on Anthropic's own page.")
  expect(card.text()).not.toContain('Claude is the only choice for now.')
  expect(card.text()).not.toContain('Other AI providers come later.')
  expect(wrapper.findAll('.card')[2]!.text()).not.toContain(explanation)
  check.resolve({ ready: true, subscription: false, message: 'Ready.', note: null, canSignIn: false, canSignInWithSubscription: false, consoleTakesKey: false })
  await flushPromises()
  expect(card.get('p.text-secondary.mt-3.mb-0').text()).toBe(explanation)
})

it('validates the step as typed and clears its reason when fixed', async () => {
  const backend = fakeBackend()
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  await wrapper.get('#limit-step').setValue('abc')
  expect(button(wrapper, 'Save the limit').attributes('disabled')).toBeDefined()
  expect(wrapper.get('#limit-step').attributes('aria-invalid')).toBe('true')
  expect(wrapper.get('#limit-step').classes()).toContain('is-invalid')
  expect(wrapper.get('#limit-step').attributes('aria-describedby')).toBe('limit-step-problem')
  expect(wrapper.get('#limit-step-problem').text()).toBe('Enter an amount like 50.00, or 0 for no limit.')
  await wrapper.get('#limit-step').setValue('5')
  expect(wrapper.get('#limit-step-problem').text()).toBe('')
  expect(wrapper.get('#limit-step').attributes('aria-invalid')).toBe('false')
  expect(button(wrapper, 'Save the limit').attributes('disabled')).toBeUndefined()
})
it.each([
  ['0', '2000', 'limit-step', 'One step can use at most $1,000. Enter 0 for no limit.'],
  ['2000', '5', 'limit-day', 'The daily limit can be at most $1,000. Enter 0 for no limit.'],
  ['10000', '5', 'limit-day', 'The daily limit can be at most $1,000. Enter 0 for no limit.'],
  ['10', '20', 'limit-step', "One step can't use more than the daily limit."],
])('validates day %s and step %s without a save', async (day, step, field, reason) => {
  const backend = fakeBackend()
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  await wrapper.get('#limit-day').setValue(day)
  await wrapper.get('#limit-step').setValue(step)
  expect(wrapper.find(`#${field}-problem`).exists()).toBe(true)
  expect(wrapper.get(`#${field}-problem`).text()).toBe(reason)
  expect(wrapper.get(`#${field}`).attributes('aria-invalid')).toBe('true')
  expect(button(wrapper, 'Save the limit').attributes('disabled')).toBeDefined()
  expect(backend.setSpendingLimit).not.toHaveBeenCalled()
})
it.each([
  [0, 0, "Saved. There's no limit."],
  [0, 5, "Saved. There's no daily limit, and one step may use at most $5.00."],
  [50, 0, 'Saved. Voice stops for the day at about $50.00, with no separate limit for one step.'],
])('saves daily %s and step %s with the no-limit message', async (dailyUsd, callUsd, message) => {
  const backend = fakeBackend({ setSpendingLimit: vi.fn().mockResolvedValue({ dailyUsd, callUsd }) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  await wrapper.get('#limit-day').setValue(String(dailyUsd))
  await wrapper.get('#limit-step').setValue(String(callUsd))
  expect(button(wrapper, 'Save the limit').attributes('disabled')).toBeUndefined()
  await button(wrapper, 'Save the limit').trigger('click')
  await flushPromises()
  expect(backend.setSpendingLimit).toHaveBeenCalledExactlyOnceWith({ slug: assistant.slug, dailyUsd, callUsd })
  expect(wrapper.get('[role="status"]').text()).toBe(message)
})

it('explains that either field can have no limit', async () => {
  const wrapper = screen(ConnectClaude, fakeBackend(), { assistant })
  await flushPromises()
  expect(wrapper.text()).toContain('Enter 0 in either box for no limit.')
})

const signedOut: ClaudeStatus = { ready: false, subscription: false, message: 'Sign in for Voice.', note: null, canSignIn: true, canSignInWithSubscription: false, consoleTakesKey: false }
const waiting = "Finish signing in on the page that opened in your browser. Voice carries on when you're done."

it('offers only Console sign-in and a secondary check in the public build', async () => {
  const wrapper = screen(ConnectClaude, fakeBackend({ claudeCheck: vi.fn().mockResolvedValue(signedOut) }), { assistant })
  await flushPromises()
  expect(wrapper.findAll('button').map(item => item.text())).toContain('Sign in with Anthropic Console')
  expect(button(wrapper, 'Sign in with Anthropic Console').classes()).toContain('btn-primary')
  expect(wrapper.findAll('button').filter(item => item.text().startsWith('Sign in with'))).toHaveLength(1)
  expect(button(wrapper, 'Check again').classes()).toEqual(['btn', 'btn-outline-secondary', 'ms-2'])
})
it('offers only a primary check when Claude Code is not installed', async () => {
  const wrapper = screen(ConnectClaude, fakeBackend({ claudeCheck: vi.fn().mockResolvedValue({ ...signedOut, canSignIn: false, canSignInWithSubscription: false, consoleTakesKey: false }) }), { assistant })
  await flushPromises()
  expect(wrapper.findAll('button').map(item => item.text())).not.toContain('Sign in with Anthropic Console')
  expect(button(wrapper, 'Check again').classes()).toContain('btn-primary')
})
it('waits for sign-in, cancels, and replaces the status with the answer', async () => {
  const pending = deferred<ClaudeStatus>()
  const backend = fakeBackend({ claudeCheck: vi.fn().mockResolvedValue(signedOut), claudeSignIn: vi.fn().mockReturnValue(pending.promise) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  expect(wrapper.findAll('button').map(item => item.text())).toContain('Sign in with Anthropic Console')
  await button(wrapper, 'Sign in with Anthropic Console').trigger('click')
  expect(wrapper.find('#limit-day').exists()).toBe(false)
  expect(wrapper.find('#limit-step').exists()).toBe(false)
  expect(backend.claudeSignIn).toHaveBeenCalledExactlyOnceWith({ subscription: false })
  expect(wrapper.get('[role="status"]').text()).toBe(waiting)
  expect(wrapper.get('[role="status"] .spinner-border').classes()).toEqual(['spinner-border', 'spinner-border-sm', 'me-2'])
  expect(wrapper.get('[role="status"] .spinner-border').attributes('aria-hidden')).toBe('true')
  expect(wrapper.find('[role="alert"]').exists()).toBe(false)
  expect(wrapper.findAll('button').map(item => item.text())).not.toContain('Check again')
  await button(wrapper, 'Cancel').trigger('click')
  expect(backend.claudeSignInCancel).toHaveBeenCalledExactlyOnceWith()
  pending.resolve({ ready: true, subscription: false, message: 'Ready after signing in.', note: null, canSignIn: false, canSignInWithSubscription: false, consoleTakesKey: false })
  await flushPromises()
  expect(wrapper.find('#limit-day').exists()).toBe(true)
  expect(wrapper.find('#limit-step').exists()).toBe(true)
  expect(wrapper.get('.alert-success').text()).toBe('Ready after signing in.')
  expect(button(wrapper, 'Next: your history').text()).toBe('Next: your history')
  wrapper.unmount()
  expect(backend.claudeSignInCancel).toHaveBeenCalledTimes(1)
})
it('ignores a failed cancel until the pending sign-in ends', async () => {
  const pending = deferred<ClaudeStatus>()
  const backend = fakeBackend({ claudeCheck: vi.fn().mockResolvedValue(signedOut), claudeSignIn: vi.fn().mockReturnValue(pending.promise), claudeSignInCancel: vi.fn().mockRejectedValue(new Error('private detail')) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  expect(wrapper.findAll('button').map(item => item.text())).toContain('Sign in with Anthropic Console')
  await button(wrapper, 'Sign in with Anthropic Console').trigger('click')
  await button(wrapper, 'Cancel').trigger('click')
  await flushPromises()
  expect(wrapper.get('[role="status"]').text()).toBe(waiting)
  pending.resolve({ ...signedOut, message: 'You stopped signing in.' })
  await flushPromises()
  expect(wrapper.get('.alert-warning').text()).toBe('You stopped signing in.')
  expect(button(wrapper, 'Sign in with Anthropic Console').text()).toBe('Sign in with Anthropic Console')
})
it.each([
  [new Error('private detail'), "Voice couldn't start signing in to Claude. Close it and open it again."],
  [{ message: 'Try signing in again.' }, 'Try signing in again.'],
])('shows a safe rejected sign-in and allows retry', async (failure, message) => {
  const backend = fakeBackend({ claudeCheck: vi.fn().mockResolvedValue(signedOut), claudeSignIn: vi.fn().mockRejectedValue(failure) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  expect(wrapper.findAll('button').map(item => item.text())).toContain('Sign in with Anthropic Console')
  await button(wrapper, 'Sign in with Anthropic Console').trigger('click')
  await flushPromises()
  expect(wrapper.get('.alert-warning').text()).toBe(message)
  expect(button(wrapper, 'Sign in with Anthropic Console').text()).toBe('Sign in with Anthropic Console')
})
it('cancels sign-in when the screen unmounts while waiting', async () => {
  const pending = deferred<ClaudeStatus>()
  const backend = fakeBackend({ claudeCheck: vi.fn().mockResolvedValue(signedOut), claudeSignIn: vi.fn().mockReturnValue(pending.promise) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  expect(wrapper.findAll('button').map(item => item.text())).toContain('Sign in with Anthropic Console')
  await button(wrapper, 'Sign in with Anthropic Console').trigger('click')
  wrapper.unmount()
  expect(backend.claudeSignInCancel).toHaveBeenCalledExactlyOnceWith()
  pending.resolve(signedOut)
  await flushPromises()
})

it('offers both sign-ins in a testers build and sends the subscription request', async () => {
  const pending = deferred<ClaudeStatus>()
  const backend = fakeBackend({ claudeCheck: vi.fn().mockResolvedValue({ ...signedOut, canSignInWithSubscription: true, consoleTakesKey: false }), claudeSignIn: vi.fn().mockReturnValue(pending.promise) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  expect(wrapper.findAll('button').filter(item => item.text().startsWith('Sign in with')).map(item => item.text())).toEqual([
    'Sign in with Anthropic Console',
    'Sign in with a Claude subscription (testers)',
  ])
  expect(button(wrapper, 'Sign in with a Claude subscription (testers)').classes()).toEqual(['btn', 'btn-outline-secondary', 'ms-2'])
  await button(wrapper, 'Sign in with a Claude subscription (testers)').trigger('click')
  expect(backend.claudeSignIn).toHaveBeenCalledExactlyOnceWith({ subscription: true })
  expect(wrapper.get('[role="status"]').text()).toBe(waiting)
  expect(wrapper.findAll('button').some(item => item.text().startsWith('Sign in with'))).toBe(false)
  pending.resolve({ ready: true, subscription: false, message: 'Ready.', note: null, canSignIn: false, canSignInWithSubscription: false, consoleTakesKey: false })
  await flushPromises()
  expect(wrapper.get('.alert-success').text()).toBe('Ready.')
})

it('shows a secondary sign-out only while signed in, calls the backend and shows success', async () => {
  const pending = deferred<ClaudeStatus>()
  const backend = fakeBackend({ claudeSignOut: vi.fn().mockReturnValue(pending.promise) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  expect(wrapper.findAll('button').some(item => item.text() === 'Sign out')).toBe(false)
  await flushPromises()
  expect(button(wrapper, 'Sign out').classes()).toEqual(['btn', 'btn-outline-secondary', 'ms-2'])
  await button(wrapper, 'Sign out').trigger('click')
  expect(backend.claudeSignOut).toHaveBeenCalledExactlyOnceWith()
  expect(button(wrapper, 'Sign out').attributes('disabled')).toBeDefined()
  pending.resolve({ ...signedOut, note: 'Signed out of Claude Code in Voice.' })
  await flushPromises()
  expect(wrapper.text()).toContain('Signed out of Claude Code in Voice.')
  expect(wrapper.get('.alert-warning').text()).toBe(signedOut.message)
  expect(wrapper.findAll('button').some(item => item.text() === 'Sign out')).toBe(false)
  expect(wrapper.findAll('button').some(item => item.text() === 'Next: your history')).toBe(false)
})
it('offers no sign-out when signed out or signing in', async () => {
  const pending = deferred<ClaudeStatus>()
  const backend = fakeBackend({ claudeCheck: vi.fn().mockResolvedValue(signedOut), claudeSignIn: vi.fn().mockReturnValue(pending.promise) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  expect(wrapper.findAll('button').some(item => item.text() === 'Sign out')).toBe(false)
  await button(wrapper, 'Sign in with Anthropic Console').trigger('click')
  expect(wrapper.findAll('button').some(item => item.text() === 'Sign out')).toBe(false)
  pending.resolve(signedOut)
  await flushPromises()
})
it.each([
  [{ message: "Claude Code signed out, but its sign-in file is still in Voice's folder. Try signing out again." }, "Claude Code signed out, but its sign-in file is still in Voice's folder. Try signing out again."],
  [{ message: 'Wait for the sign-in to finish or cancel it, then sign out.' }, 'Wait for the sign-in to finish or cancel it, then sign out.'],
  [new Error('private detail'), "Voice couldn't sign out of Claude Code. Try again."],
])('shows a safe sign-out failure and allows another attempt', async (failure, message) => {
  const backend = fakeBackend({ claudeSignOut: vi.fn().mockRejectedValue(failure) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  await button(wrapper, 'Sign out').trigger('click')
  await flushPromises()
  expect(wrapper.get('.alert-danger').text()).toBe(message)
  expect(wrapper.text()).not.toContain('Signed out of Claude Code in Voice.')
  expect(button(wrapper, 'Sign out').attributes('disabled')).toBeUndefined()
})
it('keeps Console sign-in available and shows a refusal from the backend', async () => {
  const message = 'Claude Code could not start the sign-in.'
  const backend = fakeBackend({ claudeCheck: vi.fn().mockResolvedValue(signedOut), claudeSignIn: vi.fn().mockResolvedValue({ ...signedOut, message }) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  await button(wrapper, 'Sign in with Anthropic Console').trigger('click')
  await flushPromises()
  expect(wrapper.get('.alert-warning').text()).toBe(message)
  expect(button(wrapper, 'Sign in with Anthropic Console').text()).toBe('Sign in with Anthropic Console')
})

it('uses the backend sign-out confirmation instead of keeping its own sentence', async () => {
  const message = 'Sign-out confirmation from the backend.'
  const backend = fakeBackend({ claudeSignOut: vi.fn().mockResolvedValue({ ...signedOut, note: message }) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  await button(wrapper, 'Sign out').trigger('click')
  await flushPromises()
  expect(wrapper.get('[role="status"]').text()).toBe(message)
})

it('shows no daily limit or dollars for a ready subscription', async () => {
  const wrapper = screen(ConnectClaude, fakeBackend({ claudeCheck: vi.fn().mockResolvedValue({ ready: true, subscription: true, message: 'Ready.', note: null, canSignIn: false, canSignInWithSubscription: false, consoleTakesKey: false }) }), { assistant })
  await flushPromises()
  const card = wrapper.findAll('section')[2]!
  expect(card.findAll('p').map(p => p.text())).toEqual(["Signed in with your Claude subscription, Voice has no daily limit: it stops for the day when Claude Code says your plan is nearly used up, and leaves the rest for you. The daily limit is for an Anthropic Console sign-in only."])
  expect(card.find('input').exists()).toBe(false)
  expect(card.text()).not.toContain('$')
  expect(card.text()).not.toContain('Save the limit')
})
it('hides limit fields until the Claude check finishes', async () => {
  const pending = deferred<ClaudeStatus>()
  const wrapper = screen(ConnectClaude, fakeBackend({ claudeCheck: vi.fn().mockReturnValue(pending.promise) }), { assistant })
  await flushPromises()
  expect(wrapper.find('#limit-day').exists()).toBe(false)
  expect(wrapper.find('#limit-step').exists()).toBe(false)
  pending.resolve({ ready: true, subscription: false, message: 'Ready.', note: null, canSignIn: false, canSignInWithSubscription: false, consoleTakesKey: false })
  await flushPromises()
  expect(wrapper.find('#limit-day').exists()).toBe(true)
  expect(button(wrapper, 'Save the limit').exists()).toBe(true)
})

it('shows dollar fields for a subscription that is not ready', async () => {
  const wrapper = screen(ConnectClaude, fakeBackend({ claudeCheck: vi.fn().mockResolvedValue({ ...signedOut, subscription: true }) }), { assistant })
  await flushPromises()
  expect(wrapper.find('#limit-day').exists()).toBe(true)
  expect(wrapper.find('#limit-step').exists()).toBe(true)
  expect(button(wrapper, 'Save the limit').exists()).toBe(true)
})

it('explains a ready subscription in exactly one first paragraph without Console or daily-limit words', async () => {
  const wrapper = screen(ConnectClaude, fakeBackend({ claudeCheck: vi.fn().mockResolvedValue({ ...signedOut, ready: true, subscription: true }) }), { assistant })
  await flushPromises()
  const card = wrapper.findAll('.card')[1]!
  expect(card.findAll('h2 + p')).toHaveLength(1)
  expect(card.get('h2 + p').text()).toBe('Voice works through your own Claude Code, signed in with your own Claude subscription, so what it does uses your plan.')
  expect(card.text()).not.toContain('Anthropic Console account')
  expect(card.text()).not.toContain('in a day')
})

it('keeps the exact first paragraph for a ready Console sign-in', async () => {
  const wrapper = screen(ConnectClaude, fakeBackend(), { assistant })
  await flushPromises()
  expect(wrapper.findAll('.card')[1]!.get('h2 + p').text()).toBe('Voice works through your own Claude Code, signed in with your own Anthropic Console account, which is billed for what it uses. It checks that now, and you set how much it may use in a day.')
})

it('keeps the exact first paragraph for a subscription that is not ready', async () => {
  const wrapper = screen(ConnectClaude, fakeBackend({ claudeCheck: vi.fn().mockResolvedValue({ ...signedOut, subscription: true }) }), { assistant })
  await flushPromises()
  expect(wrapper.findAll('.card')[1]!.get('h2 + p').text()).toBe('Voice works through your own Claude Code, signed in with your own Anthropic Console account, which is billed for what it uses. It checks that now, and you set how much it may use in a day.')
})

it('keeps the Console first paragraph while checking and changes it after a ready subscription resolves', async () => {
  const pending = deferred<ClaudeStatus>()
  const wrapper = screen(ConnectClaude, fakeBackend({ claudeCheck: vi.fn().mockReturnValue(pending.promise) }), { assistant })
  await flushPromises()
  expect(wrapper.findAll('.card')[1]!.get('h2 + p').text()).toBe('Voice works through your own Claude Code, signed in with your own Anthropic Console account, which is billed for what it uses. It checks that now, and you set how much it may use in a day.')
  pending.resolve({ ...signedOut, ready: true, subscription: true }); await flushPromises()
  expect(wrapper.findAll('.card')[1]!.findAll('h2 + p')).toHaveLength(1)
  expect(wrapper.findAll('.card')[1]!.get('h2 + p').text()).toBe('Voice works through your own Claude Code, signed in with your own Claude subscription, so what it does uses your plan.')
})

const keyStatus = { ...signedOut, consoleTakesKey: true }
const keyFooter = "Voice never sees your password. It keeps your Anthropic Console API key in this computer's password store and gives it only to Claude Code. Its sign-in is separate from the Claude app and from the Claude Code you use yourself."
it('offers a password key field instead of Console sign-in on a Mac', async () => {
  const backend = fakeBackend({ claudeCheck: vi.fn().mockResolvedValue(keyStatus) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  const input = wrapper.get('#console-key')
  expect(input.attributes()).toMatchObject({ type: 'password', autocomplete: 'off', autocapitalize: 'off', spellcheck: 'false', 'aria-describedby': 'console-key-help' })
  expect(button(wrapper, 'Save the key').attributes('disabled')).toBeDefined()
  await input.setValue('  ')
  expect(button(wrapper, 'Save the key').attributes('disabled')).toBeDefined()
  await wrapper.get('form').trigger('submit')
  expect(backend.claudeSaveKey).not.toHaveBeenCalled()
  expect(wrapper.findAll('button').some(item => item.text() === 'Sign in with Anthropic Console')).toBe(false)
  expect(wrapper.get('p.text-secondary.mt-3.mb-0').text()).toBe(keyFooter)
  expect(wrapper.get('#console-key-help').text()).toBe("Make a key at console.anthropic.com, under API keys. Voice keeps it in this computer's password store and gives it only to Claude Code. What Claude Code does with it is billed to your Console account.")
})
it('clears the key before sending it, waits, and shows the ready reply', async () => {
  const pending = deferred<ClaudeStatus>()
  const backend = fakeBackend({ claudeCheck: vi.fn().mockResolvedValue(keyStatus) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  backend.claudeSaveKey = vi.fn().mockReturnValue(pending.promise)
  await flushPromises()
  const apiKey = `sk-ant-api03-${'a'.repeat(40)}`
  await wrapper.get('#console-key').setValue(`  ${apiKey}  `)
  await wrapper.get('form').trigger('submit')
  expect(backend.claudeSaveKey).toHaveBeenCalledExactlyOnceWith({ apiKey })
  expect(wrapper.find('#console-key').exists()).toBe(false)
  expect(wrapper.get('[role="status"]').text()).toBe('Checking your key with Claude Code…')
  expect(wrapper.find('[role="status"] .spinner-border').exists()).toBe(true)
  pending.resolve({ ...keyStatus, ready: true, canSignIn: false, message: 'Ready with the key.' })
  await flushPromises()
  expect(wrapper.get('.alert-success').text()).toBe('Ready with the key.')
  expect(wrapper.get('p.text-secondary.mt-3.mb-0').text()).toBe(keyFooter)
})
it.each([
  [new Error('private detail'), "Voice couldn't keep your key. Close it and open it again."],
  [{ message: 'Try copying the key again.' }, 'Try copying the key again.'],
])('clears a refused key and shows a safe failure', async (failure, message) => {
  const backend = fakeBackend({ claudeCheck: vi.fn().mockResolvedValue(keyStatus) })
  backend.claudeSaveKey = vi.fn().mockRejectedValue(failure)
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  await wrapper.get('#console-key').setValue(`sk-ant-api03-${'a'.repeat(40)}`)
  await wrapper.get('form').trigger('submit')
  await flushPromises()
  expect(wrapper.get('.alert-warning').text()).toBe(message)
  expect((wrapper.get('#console-key').element as HTMLInputElement).value).toBe('')
  expect(button(wrapper, 'Save the key').attributes('disabled')).toBeDefined()
})

it.each(['Check again', 'Sign in with a Claude subscription (testers)'])(
  'clears an unsaved key after %s even when the key field is offered again', async action => {
    const offered = { ...keyStatus, canSignInWithSubscription: true }
    const backend = fakeBackend({
      claudeCheck: vi.fn().mockResolvedValue(offered),
      claudeSignIn: vi.fn().mockResolvedValue(offered),
    })
    const wrapper = screen(ConnectClaude, backend, { assistant })
    await flushPromises()
    await wrapper.get('#console-key').setValue(`sk-ant-api03-${'a'.repeat(40)}`)
    await button(wrapper, action).trigger('click')
    await flushPromises()
    expect(wrapper.get<HTMLInputElement>('#console-key').element.value).toBe('')
    expect(button(wrapper, 'Save the key').attributes('disabled')).toBeDefined()
  },
)


it('shows the model-server next step without Claude or spending cards', async () => {
  const backend = fakeBackend({ assistantProvider: vi.fn().mockResolvedValue({ chosen: 'self-hosted', inUse: 'self-hosted', server: { address: 'http://127.0.0.1:11434/', model: 'example-model', network: false } }) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  expect(wrapper.text()).toContain('Which AI it uses')
  expect(wrapper.text()).not.toContain('Connect Claude')
  expect(wrapper.text()).not.toContain('How much it may use')
  expect(wrapper.text()).toContain("Your model server runs on your own machines, so there's nothing to sign in to and nothing to pay.")
  expect(backend.assistantProvider).toHaveBeenCalledExactlyOnceWith({ slug: assistant.slug })
  await button(wrapper, 'Next: your history').trigger('click')
  expect(wrapper.emitted('next')).toEqual([[]])
})
it('keeps the Claude cards when Claude Code is in use and removes the old footnote', async () => {
  const wrapper = screen(ConnectClaude, fakeBackend(), { assistant })
  await flushPromises()
  expect(wrapper.text()).toContain('Which AI it uses')
  expect(wrapper.text()).toContain('Connect Claude')
  expect(wrapper.text()).toContain('How much it may use')
  expect(wrapper.text()).not.toContain('Claude is the only choice for now.')
  expect(wrapper.text()).not.toContain('Other AI providers come later.')
})

const providerServer = { address: 'http://127.0.0.1:11434/', model: 'example-model', network: false }
it.each(['self-hosted', 'claude-code', null] as const)('starts Claude checks only for choice %s', async chosen => {
  const backend = fakeBackend({ assistantProvider: vi.fn().mockResolvedValue({ chosen, inUse: 'self-hosted', server: providerServer }) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  expect(backend.claudeCheck).toHaveBeenCalledTimes(chosen === 'self-hosted' ? 0 : 1)
  expect(backend.spendingLimit).toHaveBeenCalledTimes(chosen === 'self-hosted' ? 0 : 1)
  expect(wrapper.text().includes('Connect Claude')).toBe(chosen !== 'self-hosted')
  expect(wrapper.text().includes('Your model server runs')).toBe(chosen === 'self-hosted')
})
it('waits for the provider read before showing either section or checking Claude', async () => {
  const pending = deferred<ProviderSetting>()
  const backend = fakeBackend({ assistantProvider: vi.fn().mockReturnValue(pending.promise) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  expect(wrapper.text()).not.toContain('Connect Claude')
  expect(wrapper.text()).not.toContain('How much it may use')
  expect(wrapper.text()).not.toContain('Your model server runs')
  expect(backend.claudeCheck).not.toHaveBeenCalled()
  expect(backend.spendingLimit).not.toHaveBeenCalled()
  pending.resolve({ chosen: 'self-hosted', inUse: 'self-hosted', server: providerServer })
  await flushPromises()
})
it('starts checks once when changed moves away from the model server', async () => {
  const backend = fakeBackend({ assistantProvider: vi.fn().mockResolvedValue({ chosen: 'self-hosted', inUse: 'self-hosted', server: providerServer }) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  expect(backend.claudeCheck).not.toHaveBeenCalled()
  const choice = wrapper.getComponent(ProviderChoice)
  choice.vm.$emit('changed', { chosen: 'claude-code', inUse: 'claude-code', server: providerServer })
  await flushPromises()
  expect(wrapper.text()).toContain('Connect Claude')
  choice.vm.$emit('changed', { chosen: 'self-hosted', inUse: 'self-hosted', server: providerServer })
  choice.vm.$emit('changed', { chosen: 'claude-code', inUse: 'claude-code', server: providerServer })
  await flushPromises()
  expect(backend.claudeCheck).toHaveBeenCalledTimes(1)
  expect(backend.spendingLimit).toHaveBeenCalledTimes(1)
})
it('shows Claude cards and checks once when the provider read fails', async () => {
  const backend = fakeBackend({ assistantProvider: vi.fn().mockRejectedValue(new Error('unavailable')) })
  const wrapper = screen(ConnectClaude, backend, { assistant })
  await flushPromises()
  expect(wrapper.text()).toContain('Connect Claude')
  expect(backend.claudeCheck).toHaveBeenCalledTimes(1)
  expect(backend.spendingLimit).toHaveBeenCalledTimes(1)
})
it('disables provider choices and saving during sign-in', async () => {
  const pending = deferred<ClaudeStatus>()
  const wrapper = screen(ConnectClaude, fakeBackend({ claudeCheck: vi.fn().mockResolvedValue(signedOut), claudeSignIn: vi.fn().mockReturnValue(pending.promise) }), { assistant })
  await flushPromises()
  await button(wrapper, 'Sign in with Anthropic Console').trigger('click')
  expect(wrapper.get('fieldset').attributes('disabled')).toBeDefined()
  for (const radio of wrapper.findAll<HTMLInputElement>('input[type="radio"]')) expect(radio.element.closest('fieldset')?.disabled).toBe(true)
  expect(button(wrapper, 'Use this').attributes('disabled')).toBeDefined()
  pending.resolve({ ...signedOut, ready: true })
  await flushPromises()
  expect(wrapper.get('fieldset').attributes('disabled')).toBeUndefined()
})
