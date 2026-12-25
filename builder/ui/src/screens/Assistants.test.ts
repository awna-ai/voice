import { flushPromises } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { assistant, button, deferred, fakeBackend, screen } from '../test-support'
import Assistants from './Assistants.vue'
import { roleMap } from './roles/test-data'

it('loads each assistant’s roles under permission and labels roles with the assistant', async () => {
  const pebble = { ...assistant, name: 'Pebble', slug: 'pebble' }
  const backend = fakeBackend({ listAssistants: vi.fn().mockResolvedValue([pebble]), roles: vi.fn().mockResolvedValue(roleMap()) })
  const wrapper = screen(Assistants, backend); await flushPromises()
  expect(backend.roles).toHaveBeenCalledExactlyOnceWith({ slug: 'pebble' })
  expect(wrapper.get('h3').text()).toBe('RolesNew')
  expect(wrapper.get('h3 .badge').classes()).toContain('bg-azure-lt')
  expect(wrapper.text()).toContain('Pebble · Designer')
  expect(wrapper.text()).toContain('Pebble · Research')
  expect(wrapper.text()).toContain('Check passed')
  const roles = wrapper.findAll('button').find(item => item.text() === 'RolesNew')!
  expect(roles.get('.badge').text()).toBe('New')
  const actions = wrapper.get('.btn-list').findAll('button').map(item => item.text())
  expect(actions).toEqual(['Open', 'RolesNew', 'Open rooms', 'Show the folder'])
  await roles.trigger('click')
  expect(wrapper.emitted('roles')).toEqual([[pebble]])
})

it('offers a suggestion for an assistant without a map', async () => {
  const pebble = { ...assistant, name: 'Pebble', slug: 'pebble' }
  const wrapper = screen(Assistants, fakeBackend({ listAssistants: vi.fn().mockResolvedValue([pebble]) })); await flushPromises()
  expect(wrapper.text()).toContain("Pebble has no roles yet. Voice can suggest them from Pebble's kinds of decision and the skills on this computer, for you to use or change.")
  const suggest = button(wrapper, 'Suggest roles')
  expect(suggest.classes()).toContain('btn-primary')
  expect(wrapper.get('.btn-list').findAll('button').map(item => item.text())).toEqual(['Open', 'Suggest roles', 'Open rooms', 'Show the folder'])
  await suggest.trigger('click')
  expect(wrapper.emitted('suggest')).toEqual([[pebble]])
})

it('opens roles when an unowned skill needs assigning', async () => {
  const pebble = { ...assistant, name: 'Pebble', slug: 'pebble' }
  const roles = roleMap()
  roles.check = { ...roles.check, passed: false, problems: [{ kind: 'unownedSkill', skill: 'release-notes' }] }
  const wrapper = screen(Assistants, fakeBackend({ listAssistants: vi.fn().mockResolvedValue([pebble]), roles: vi.fn().mockResolvedValue(roles) })); await flushPromises()
  expect(wrapper.get('.alert-warning').text()).toContain('1 skill needs a role')
  expect(wrapper.get('.alert-warning code').text()).toBe('release-notes')
  expect(wrapper.get('.alert-warning p').text()).toBe("release-notes is new on this computer, and none of Pebble's roles owns it yet.")
  await button(wrapper, 'Give it a role').trigger('click')
  expect(wrapper.emitted('roles')).toEqual([[pebble]])
})

it('isolates a roles read failure to its assistant and keeps the others usable', async () => {
  const pebble = { ...assistant, name: 'Pebble', slug: 'pebble' }
  const quill = { ...assistant, name: 'Quill', slug: 'quill' }
  const pending = deferred<ReturnType<typeof roleMap>>()
  const backend = fakeBackend({ listAssistants: vi.fn().mockResolvedValue([pebble, quill]), roles: vi.fn().mockRejectedValueOnce({ message: 'The roles could not be read.' }).mockReturnValueOnce(pending.promise) })
  const wrapper = screen(Assistants, backend); await flushPromises()
  expect(backend.roles).toHaveBeenCalledTimes(2)
  const rows = wrapper.findAll('.list-group-item')
  expect(rows[0]!.get('.alert-danger.small').text()).toBe('The roles could not be read.')
  expect(rows[1]!.find('.alert-danger').exists()).toBe(false)
  pending.resolve(roleMap()); await flushPromises()
  expect(rows[1]!.text()).toContain('Quill · Designer')
  await rows[1]!.findAll('button').find(item => item.text() === 'Open')!.trigger('click')
  expect(wrapper.emitted('open')).toEqual([[quill]])
})

it('shows the background note with the Dock action in bold when Voice keeps running', async () => {
  const wrapper = screen(Assistants, fakeBackend({
    appInfo: vi.fn().mockResolvedValue({ version: '1.2.3', agents: [], keepsRunningInBackground: true }),
  }))
  expect(wrapper.find('[role="note"]').exists()).toBe(false)
  await flushPromises()
  const note = wrapper.get('[role="note"]')
  expect(note.text()).toBe('Voice keeps your assistants available after you close its window. To stop it, right-click Voice in the Dock and choose Stop Running in Background.')
  expect(note.get('strong').text()).toBe('Stop Running in Background')
  expect(wrapper.get('h2').element.nextElementSibling).toBe(note.element)
})
it('hides the background note when Voice does not keep running', async () => {
  const backend = fakeBackend({
    appInfo: vi.fn().mockResolvedValue({ version: '1.2.3', agents: [], keepsRunningInBackground: false }),
  })
  const wrapper = screen(Assistants, backend)
  await flushPromises()
  expect(backend.appInfo).toHaveBeenCalledOnce()
  expect(wrapper.find('[role="note"]').exists()).toBe(false)
})
it('still renders the list without a note when app info fails', async () => {
  const backend = fakeBackend({
    appInfo: vi.fn().mockRejectedValue(new Error('private detail')),
    listAssistants: vi.fn().mockResolvedValue([assistant]),
  })
  const wrapper = screen(Assistants, backend)
  await flushPromises()
  expect(backend.appInfo).toHaveBeenCalledOnce()
  expect(wrapper.find('[role="note"]').exists()).toBe(false)
  expect(wrapper.get('.list-group-item strong').text()).toBe('Example')
  expect(wrapper.find('[role="alert"]').exists()).toBe(false)
  expect(wrapper.text()).not.toContain('private detail')
})
it('still shows the background note when looking for assistants fails', async () => {
  const wrapper = screen(Assistants, fakeBackend({
    appInfo: vi.fn().mockResolvedValue({ version: '1.2.3', agents: [], keepsRunningInBackground: true }),
    listAssistants: vi.fn().mockRejectedValue(new Error('private detail')),
  }))
  await flushPromises()
  expect(wrapper.get('[role="note"]').text()).toContain('Voice keeps your assistants available')
  expect(wrapper.get('[role="alert"]').text()).toBe("Voice couldn't look for your assistants. Close it and open it again.")
})

it('announces loading, then shows the empty list and make action', async () => {
  const wrapper = screen(Assistants)
  expect(wrapper.get('[role="status"]').text()).toBe('Looking for your assistants…')
  await flushPromises()
  expect(wrapper.get('h2').text()).toBe('Your assistants')
  expect(wrapper.text()).toContain("You haven't made an assistant yet.")
  await button(wrapper, 'Make a new one').trigger('click')
  expect(wrapper.emitted('make')).toHaveLength(1)
})
it('shows a safe list error without leaking a rejection', async () => {
  const wrapper = screen(Assistants, fakeBackend({ listAssistants: vi.fn().mockRejectedValue(new Error('private detail')) }))
  await flushPromises()
  expect(wrapper.get('[role="alert"]').text()).toBe("Voice couldn't look for your assistants. Close it and open it again.")
  expect(wrapper.text()).not.toContain('private detail')
})
it('keeps backend order, shows status, opens and reveals each assistant', async () => {
  const second = { ...assistant, slug: 'another', name: 'Another', consent: { agreed: true, agreedOn: '2026-10-25' } }
  const backend = fakeBackend({ listAssistants: vi.fn().mockResolvedValue([assistant, second]), showAssistantFolder: vi.fn().mockRejectedValue({ message: 'Folder could not open.' }) })
  const wrapper = screen(Assistants, backend)
  await flushPromises()
  const items = wrapper.findAll('.list-group-item')
  expect(items.map(item => item.get('strong').text())).toEqual(['Example', 'Another'])
  expect(items[0]!.text()).toContain('Learns from Sample')
  expect(items[0]!.text()).toContain('Needs your permission')
  expect(items[1]!.text()).toContain('Permission given')
  await items[1]!.findAll('button')[0]!.trigger('click')
  expect(wrapper.emitted('open')).toEqual([[second]])
  await items[0]!.findAll('button').find(item => item.text() === 'Show the folder')!.trigger('click')
  await flushPromises()
  expect(backend.showAssistantFolder).toHaveBeenCalledExactlyOnceWith({ slug: 'example' })
  expect(items[0]!.get('[role="alert"]').text()).toBe('Folder could not open.')
  expect(items[1]!.find('[role="alert"]').exists()).toBe(false)
})

const waitingChange = {
  id: 'prop-one', drafted: '2026-12-02', summary: 'Offer a smaller first step.',
  learnedFrom: 1, approved: false,
  points: [{ why: 'Start small.', before: ['Wait for everything.'], after: ['Try one part.'] }],
}
const emptyWaiting = { change: null, closed: null, refused: null }
const waits = { ...emptyWaiting, change: waitingChange }

it('shows the waiting change, its points and both answer buttons inside the row', async () => {
  const backend = fakeBackend({ listAssistants: vi.fn().mockResolvedValue([assistant]), waitingChange: vi.fn().mockResolvedValue(waits) })
  const wrapper = screen(Assistants, backend)
  await flushPromises()
  expect(backend.waitingChange).toHaveBeenCalledExactlyOnceWith({ slug: 'example' })
  const row = wrapper.get('.list-group-item')
  expect(row.findAll('strong').map(item => item.text())).toContain('A change to Example waits for you')
  expect(row.text()).toContain(waitingChange.summary)
  expect(row.get('details summary').text()).toBe('See the change')
  expect(row.get('details').findAll('small').map(item => item.text())).toEqual(['Before', 'After'])
  expect(row.get('details').findAll('li').map(item => item.text())).toEqual(['Wait for everything.', 'Try one part.'])
  expect(button(wrapper, 'Approve').classes()).toContain('btn-primary')
  expect(button(wrapper, 'Decline').classes()).toContain('btn-secondary')
  expect(row.text()).toContain('Approve: Example changes only after the change is tested on all your answers and nothing gets worse. Decline: nothing changes, and your answers stay saved for the next change.')
})
it.each([true, false])('saves the answer exactly once, approve=%s, with both buttons disabled', async approve => {
  const call = deferred<{ change: null, refused: null, closed: { id: string, decision: 'approved' | 'declined', elsewhere: boolean, next: null } }>()
  const backend = fakeBackend({ listAssistants: vi.fn().mockResolvedValue([assistant]), waitingChange: vi.fn().mockResolvedValue(waits), answerWaitingChange: vi.fn().mockReturnValue(call.promise) })
  const wrapper = screen(Assistants, backend)
  await flushPromises()
  await button(wrapper, approve ? 'Approve' : 'Decline').trigger('click')
  expect(button(wrapper, 'Approve').attributes('disabled')).toBeDefined()
  expect(button(wrapper, 'Decline').attributes('disabled')).toBeDefined()
  window.dispatchEvent(new Event('focus'))
  await flushPromises()
  expect(backend.waitingChange).toHaveBeenCalledOnce()
  call.resolve({ change: null, refused: null, closed: { id: waitingChange.id, decision: approve ? 'approved' : 'declined', elsewhere: false, next: null } })
  await flushPromises()
  expect(backend.answerWaitingChange).toHaveBeenCalledExactlyOnceWith({ slug: 'example', id: 'prop-one', approve })
  expect(wrapper.get(approve ? '.alert-success' : '.alert-info').text()).toBe(approve
    ? 'Approved. Open Example and test the change on Review to put it to use.'
    : 'Declined. Nothing changed; your answers stay saved for the next change.')
  expect(wrapper.find('details').exists()).toBe(false)
  expect(wrapper.findAll('button').map(item => item.text())).not.toContain('Approve')
  expect(wrapper.findAll('button').map(item => item.text())).not.toContain('Decline')
  window.dispatchEvent(new Event('focus'))
  await flushPromises()
  expect(wrapper.text()).not.toContain('answered elsewhere')
})
it('shows that a superseded change no longer applies', async () => {
  const wrapper = screen(Assistants, fakeBackend({ listAssistants: vi.fn().mockResolvedValue([assistant]), waitingChange: vi.fn().mockResolvedValue(waits),
    answerWaitingChange: vi.fn().mockResolvedValue({ ...emptyWaiting, closed: { id: waitingChange.id, decision: 'superseded', elsewhere: false, next: null } }),
  }))
  await flushPromises()
  await button(wrapper, 'Approve').trigger('click')
  await flushPromises()
  expect(wrapper.get('.alert-info').text()).toBe("Example's decisions changed since this change was drafted, so it no longer applies. Your answers stay saved for the next change.")
  expect(wrapper.find('details').exists()).toBe(false)
})
it('re-reads on focus and reports that the change was answered elsewhere, then removes the listener', async () => {
  const backend = fakeBackend({ listAssistants: vi.fn().mockResolvedValue([assistant]), waitingChange: vi.fn().mockResolvedValueOnce(waits)
    .mockResolvedValue({ ...emptyWaiting, closed: { id: waitingChange.id, decision: 'approved', elsewhere: true, next: null } }),
  })
  const wrapper = screen(Assistants, backend)
  await flushPromises()
  expect(wrapper.find('details').exists()).toBe(true)
  window.dispatchEvent(new Event('focus'))
  await flushPromises()
  expect(backend.waitingChange).toHaveBeenCalledTimes(2)
  expect(wrapper.text()).toContain('The change to Example was answered elsewhere.')
  expect(wrapper.find('details').exists()).toBe(false)
  expect(wrapper.findAll('button').map(item => item.text())).not.toContain('Approve')
  expect(wrapper.findAll('button').map(item => item.text())).not.toContain('Decline')
  wrapper.unmount()
  window.dispatchEvent(new Event('focus'))
  await flushPromises()
  expect(backend.waitingChange).toHaveBeenCalledTimes(2)
})
it('shows a refused waiting file without answer buttons', async () => {
  const wrapper = screen(Assistants, fakeBackend({ listAssistants: vi.fn().mockResolvedValue([assistant]), waitingChange: vi.fn().mockResolvedValue({ ...emptyWaiting, refused: 'The waiting file failed a check.' }) }))
  await flushPromises()
  expect(wrapper.get('.alert-warning.small').text()).toBe('The waiting file failed a check.')
  expect(wrapper.find('details').exists()).toBe(false)
  expect(wrapper.findAll('button').map(item => item.text())).not.toContain('Approve')
})
it('keeps the change and buttons when saving an answer fails', async () => {
  const backend = fakeBackend({ listAssistants: vi.fn().mockResolvedValue([assistant]), waitingChange: vi.fn().mockResolvedValue(waits), answerWaitingChange: vi.fn().mockRejectedValue({ message: 'The answer could not be saved.' }) })
  const wrapper = screen(Assistants, backend)
  await flushPromises()
  await button(wrapper, 'Approve').trigger('click')
  await flushPromises()
  expect(wrapper.get('.alert-danger.small').text()).toBe('The answer could not be saved.')
  expect(wrapper.get('details summary').text()).toBe('See the change')
  expect(button(wrapper, 'Approve').attributes('disabled')).toBeUndefined()
  expect(button(wrapper, 'Decline').attributes('disabled')).toBeUndefined()
})
it('leaves the original row when there is no waiting change', async () => {
  const wrapper = screen(Assistants, fakeBackend({ listAssistants: vi.fn().mockResolvedValue([assistant]), waitingChange: vi.fn().mockResolvedValue(emptyWaiting) }))
  await flushPromises()
  expect(wrapper.findAll('.list-group-item button').map(item => item.text())).toEqual(expect.arrayContaining(['Open', 'Show the folder']))
  expect(wrapper.find('details').exists()).toBe(false)
  expect(wrapper.find('.alert').exists()).toBe(false)
  expect(wrapper.text()).not.toContain('waits for you')
  expect(wrapper.text()).not.toContain('answered elsewhere')
})
it('isolates a failed waiting read while reading other assistants in parallel', async () => {
  const call = deferred<typeof waits>()
  const backend = fakeBackend({ listAssistants: vi.fn().mockResolvedValue([assistant, { ...assistant, slug: 'another', name: 'Another' }]),
    waitingChange: vi.fn().mockRejectedValueOnce(new Error('private detail')).mockReturnValueOnce(call.promise),
  })
  const wrapper = screen(Assistants, backend)
  await flushPromises()
  expect(backend.waitingChange).toHaveBeenCalledTimes(2)
  expect(wrapper.findAll('.list-group-item')).toHaveLength(2)
  call.resolve(waits)
  await flushPromises()
  expect(wrapper.text()).toContain('A change to Another waits for you')
  expect(wrapper.text()).not.toContain('private detail')
  expect(wrapper.find('.alert-danger').exists()).toBe(false)
})

it('replaces an earlier answer error when focus discovers an outside answer', async () => {
  const backend = fakeBackend({ listAssistants: vi.fn().mockResolvedValue([assistant]),
    waitingChange: vi.fn().mockResolvedValueOnce(waits).mockResolvedValue({ ...emptyWaiting, closed: { id: waitingChange.id, decision: 'approved', elsewhere: true, next: null } }),
    answerWaitingChange: vi.fn().mockRejectedValue({ message: 'The answer could not be saved.' }),
  })
  const wrapper = screen(Assistants, backend)
  await flushPromises()
  await button(wrapper, 'Approve').trigger('click')
  await flushPromises()
  expect(wrapper.find('.alert-danger').exists()).toBe(true)
  window.dispatchEvent(new Event('focus'))
  await flushPromises()
  expect(wrapper.text()).toContain('The change to Example was answered elsewhere.')
  expect(wrapper.find('.alert-danger').exists()).toBe(false)
})

it.each(['approved', 'declined'] as const)('uses the backend %s decision for an answer given here but missed by the page', async decision => {
  const backend = fakeBackend({ listAssistants: vi.fn().mockResolvedValue([assistant]),
    waitingChange: vi.fn().mockResolvedValueOnce(waits).mockResolvedValue({ ...emptyWaiting, closed: { id: waitingChange.id, decision, elsewhere: false, next: null } }),
  })
  const wrapper = screen(Assistants, backend)
  await flushPromises()
  window.dispatchEvent(new Event('focus'))
  await flushPromises()
  expect(wrapper.get(decision === 'approved' ? '.alert-success' : '.alert-info').text()).toBe(decision === 'approved'
    ? 'Approved. Open Example and test the change on Review to put it to use.'
    : 'Declined. Nothing changed; your answers stay saved for the next change.')
  expect(wrapper.text()).not.toContain('answered elsewhere')
  expect(wrapper.find('details').exists()).toBe(false)
})
it('reports a superseded change on re-read even without an answer', async () => {
  const backend = fakeBackend({ listAssistants: vi.fn().mockResolvedValue([assistant]),
    waitingChange: vi.fn().mockResolvedValueOnce(waits).mockResolvedValue({ ...emptyWaiting, closed: { id: waitingChange.id, decision: 'superseded', elsewhere: true, next: null } }),
  })
  const wrapper = screen(Assistants, backend)
  await flushPromises()
  window.dispatchEvent(new Event('focus'))
  await flushPromises()
  expect(wrapper.get('.alert-info').text()).toBe("Example's decisions changed since this change was drafted, so it no longer applies. Your answers stay saved for the next change.")
  expect(wrapper.text()).not.toContain('answered elsewhere')
})
it.each([null, 'The waiting file failed a check.'])('makes no elsewhere claim when a re-read returns refused=%s', async refused => {
  const backend = fakeBackend({ listAssistants: vi.fn().mockResolvedValue([assistant]),
    waitingChange: vi.fn().mockResolvedValueOnce(waits).mockResolvedValue({ ...emptyWaiting, refused }),
  })
  const wrapper = screen(Assistants, backend)
  await flushPromises()
  window.dispatchEvent(new Event('focus'))
  await flushPromises()
  expect(wrapper.text()).not.toContain('answered elsewhere')
  expect(wrapper.find('details').exists()).toBe(false)
  expect(wrapper.find('.alert-warning').exists()).toBe(refused !== null)
  if (refused) expect(wrapper.get('.alert-warning').text()).toBe(refused)
})
it('discards a focus read started before a completed answer', async () => {
  const read = deferred<typeof waits>()
  const backend = fakeBackend({ listAssistants: vi.fn().mockResolvedValue([assistant]),
    waitingChange: vi.fn().mockResolvedValueOnce(waits).mockReturnValueOnce(read.promise),
    answerWaitingChange: vi.fn().mockResolvedValue({ ...emptyWaiting, closed: { id: waitingChange.id, decision: 'approved', elsewhere: false, next: null } }),
  })
  const wrapper = screen(Assistants, backend)
  await flushPromises()
  window.dispatchEvent(new Event('focus'))
  expect(backend.waitingChange).toHaveBeenCalledTimes(2)
  await button(wrapper, 'Approve').trigger('click')
  await flushPromises()
  read.resolve(waits)
  await flushPromises()
  expect(wrapper.get('.alert-success').text()).toBe('Approved. Open Example and test the change on Review to put it to use.')
  expect(wrapper.find('details').exists()).toBe(false)
  expect(wrapper.findAll('button').map(item => item.text())).not.toContain('Approve')
  expect(wrapper.findAll('button').map(item => item.text())).not.toContain('Decline')
})
it('replaces the old answer line when a later read finds a new change', async () => {
  const newChange = { ...waitingChange, id: 'prop-two', summary: 'Try another first step.' }
  const backend = fakeBackend({ listAssistants: vi.fn().mockResolvedValue([assistant]),
    waitingChange: vi.fn().mockResolvedValueOnce(waits).mockResolvedValue({ ...emptyWaiting, change: newChange }),
    answerWaitingChange: vi.fn().mockResolvedValue({ ...emptyWaiting, closed: { id: waitingChange.id, decision: 'approved', elsewhere: false, next: null } }),
  })
  const wrapper = screen(Assistants, backend)
  await flushPromises()
  await button(wrapper, 'Approve').trigger('click')
  await flushPromises()
  expect(wrapper.find('.alert-success').exists()).toBe(true)
  window.dispatchEvent(new Event('focus'))
  await flushPromises()
  expect(wrapper.find('.alert-success').exists()).toBe(false)
  expect(wrapper.text()).toContain(newChange.summary)
  expect(button(wrapper, 'Approve').exists()).toBe(true)
  await button(wrapper, 'Decline').trigger('click')
  await flushPromises()
  expect(backend.answerWaitingChange).toHaveBeenLastCalledWith({ slug: 'example', id: 'prop-two', approve: false })
})
it('re-reads only the failed answers assistant, preserves its error, then clears it on focus', async () => {
  const backend = fakeBackend({ listAssistants: vi.fn().mockResolvedValue([assistant, { ...assistant, slug: 'another', name: 'Another' }]),
    waitingChange: vi.fn().mockResolvedValueOnce(waits).mockResolvedValueOnce(emptyWaiting)
      .mockResolvedValue({ ...emptyWaiting, closed: { id: waitingChange.id, decision: 'approved', elsewhere: false, next: null } }),
    answerWaitingChange: vi.fn().mockRejectedValue({ message: 'The answer could not be saved.' }),
  })
  const wrapper = screen(Assistants, backend)
  await flushPromises()
  await button(wrapper, 'Approve').trigger('click')
  await flushPromises()
  expect(backend.waitingChange).toHaveBeenCalledTimes(3)
  expect(backend.waitingChange).toHaveBeenNthCalledWith(3, { slug: 'example' })
  expect(wrapper.get('.alert-danger.small').text()).toBe('The answer could not be saved.')
  expect(wrapper.get('.alert-success').text()).toBe('Approved. Open Example and test the change on Review to put it to use.')
  window.dispatchEvent(new Event('focus'))
  await flushPromises()
  expect(wrapper.find('.alert-danger').exists()).toBe(false)
})

it.each([
  [{ kind: 'testsHere', saves: true, savePage: false }, 'Approved. Within five minutes Voice tests the change on all your answers, keeps it only if nothing gets worse, and saves Example.'],
  [{ kind: 'testsHere', saves: false, savePage: true }, "Approved. Within five minutes Voice tests the change on all your answers and keeps it only if nothing gets worse. Then open Example's Save page to save it."],
  [{ kind: 'testsHere', saves: false, savePage: false }, "Approved. Within five minutes Voice tests the change on all your answers and keeps it only if nothing gets worse. Example isn't saved anywhere yet, so a kept change stays in Example's folder on this computer."],
  [{ kind: 'testOnReview' }, 'Approved. Open Example and test the change on Review to put it to use.'],
  [null, 'Approved. Open Example and test the change on Review to put it to use.'],
])('explains the next step for an approved change: %j', async (next, line) => {
  const wrapper = screen(Assistants, fakeBackend({
    listAssistants: vi.fn().mockResolvedValue([assistant]), waitingChange: vi.fn().mockResolvedValue(waits),
    answerWaitingChange: vi.fn().mockResolvedValue({ ...emptyWaiting, closed: { id: waitingChange.id, decision: 'approved', elsewhere: false, next } }),
  }))
  await flushPromises()
  await button(wrapper, 'Approve').trigger('click')
  expect(wrapper.get('.alert-success').text()).toBe(line)
})

const practiceRound = {
  id: 'practice-2026-12-03', drafted: '2026-12-03', questions: [
    { n: 1, kind: 'scope', question: 'Choose a first step.', options: [{ letter: 'a', label: 'Small', description: 'Try one part.' }, { letter: 'b', label: 'Large', description: '' }] },
    { n: 2, kind: 'sequencing', question: 'What comes next?', options: [{ letter: 'a', label: 'Pause', description: 'Check the result.' }, { letter: 'b', label: 'Continue', description: '' }] },
  ],
}
const practiceView = { round: practiceRound, refused: null }
const noPractice = { round: null, refused: null }
const practiceSaved = { kept: 2, refused: 0, unanswered: 0, line: '2 answers became tests, Voice refused 0, and 0 questions had no answer.' }
function practiceBackend(overrides: Parameters<typeof fakeBackend>[0] = {}) {
  return fakeBackend({ listAssistants: vi.fn().mockResolvedValue([assistant]), practiceRound: vi.fn().mockResolvedValue(practiceView), ...overrides })
}

it('practice: shows the questions and default skips with the exact drafted copy', async () => {
  const backend = practiceBackend()
  const wrapper = screen(Assistants, backend); await flushPromises()
  expect(backend.practiceRound).toHaveBeenCalledExactlyOnceWith({ slug: 'example' })
  expect(wrapper.text()).toContain('Example has practice questions for you')
  expect(wrapper.text()).toContain("Drafted 2026-12-03. Answer the ones you want and leave the rest. Each answer becomes a test that Example's changes must pass.")
  expect(wrapper.findAll('legend').map(item => item.text())).toEqual(['1. Choose a first step.', '2. What comes next?'])
  for (const field of wrapper.findAll('fieldset')) {
    expect(field.get('input[value="skip"]').element).toHaveProperty('checked', true)
    expect(field.text()).toContain('Skip this question')
    expect(field.text()).toContain('Answer in my own words')
  }
  expect(wrapper.findAll('fieldset strong').map(item => item.text())).toEqual(['Small', 'Large', 'Pause', 'Continue'])
  expect(wrapper.findAll('fieldset .form-check-label')[1]!.text()).toBe('Small Try one part.')
  expect(wrapper.text()).toContain('Try one part.')
  expect(wrapper.text()).toContain('Check the result.')
  expect(wrapper.text()).toContain('Only you answer these. Example never answers its own practice questions.')
})
it('practice: saves sorted picks and trimmed words exactly once and shows the returned success line', async () => {
  const backend = practiceBackend({ practiceRound: vi.fn().mockResolvedValueOnce(practiceView).mockResolvedValue(noPractice), answerPracticeRound: vi.fn().mockResolvedValue(practiceSaved) })
  const wrapper = screen(Assistants, backend); await flushPromises()
  const fields = wrapper.findAll('fieldset')
  await fields[0]!.get('input[value="b"]').setValue()
  await fields[1]!.get('input[value="words"]').setValue()
  expect(fields[1]!.get('label.visually-hidden').text()).toBe('Your own words for question 2')
  expect(fields[1]!.get('textarea').attributes()).toMatchObject({ rows: '3', maxlength: '2000' })
  await fields[1]!.get('textarea').setValue('  Keep it short.  ')
  await button(wrapper, 'Save my answers').trigger('click'); await flushPromises()
  expect(backend.answerPracticeRound).toHaveBeenCalledExactlyOnceWith({ slug: 'example', round: practiceRound.id, picks: [{ n: 1, letter: 'b' }], words: [{ n: 2, text: 'Keep it short.' }] })
  expect(wrapper.get('p.text-success').text()).toBe(practiceSaved.line)
  expect(wrapper.find('fieldset').exists()).toBe(false)
  expect(backend.practiceRound).toHaveBeenCalledTimes(2)
})
it('practice: disables skipped, blank and in-flight saves and ignores a second click', async () => {
  const call = deferred<typeof practiceSaved>()
  const backend = practiceBackend({ answerPracticeRound: vi.fn().mockReturnValue(call.promise), practiceRound: vi.fn().mockResolvedValueOnce(practiceView).mockResolvedValue(noPractice) })
  const wrapper = screen(Assistants, backend); await flushPromises()
  expect(button(wrapper, 'Save my answers').attributes('disabled')).toBeDefined()
  await wrapper.get('fieldset input[value="words"]').setValue()
  await wrapper.get('textarea').setValue('   ')
  expect(button(wrapper, 'Save my answers').attributes('disabled')).toBeDefined()
  await wrapper.get('textarea').setValue('Brief.')
  expect(button(wrapper, 'Save my answers').attributes('disabled')).toBeUndefined()
  await button(wrapper, 'Save my answers').trigger('click')
  expect(button(wrapper, 'Save my answers').attributes('disabled')).toBeDefined()
  await button(wrapper, 'Save my answers').trigger('click')
  window.dispatchEvent(new Event('focus')); await flushPromises()
  expect(backend.practiceRound).toHaveBeenCalledOnce()
  expect(backend.answerPracticeRound).toHaveBeenCalledOnce()
  call.resolve(practiceSaved); await flushPromises()
})
it.each([new Error('private detail'), { message: 'The round changed.' }])('practice: keeps every pick and word after a failed save: %j', async failure => {
  const backend = practiceBackend({ answerPracticeRound: vi.fn().mockRejectedValue(failure) })
  const wrapper = screen(Assistants, backend); await flushPromises()
  const fields = wrapper.findAll('fieldset')
  await fields[0]!.get('input[value="b"]').setValue()
  await fields[1]!.get('input[value="words"]').setValue()
  await fields[1]!.get('textarea').setValue('  Keep it short.  ')
  await button(wrapper, 'Save my answers').trigger('click'); await flushPromises()
  expect(wrapper.get('.alert-danger.small').text()).toBe(failure instanceof Error ? "Voice couldn't save your answers. Try again." : failure.message)
  expect(fields[0]!.get('input[value="b"]').element).toHaveProperty('checked', true)
  expect(fields[1]!.get('textarea').element).toHaveProperty('value', '  Keep it short.  ')
  expect(backend.practiceRound).toHaveBeenCalledTimes(2)
})
it('practice: shows a refused round as a warning with no form', async () => {
  const wrapper = screen(Assistants, practiceBackend({ practiceRound: vi.fn().mockResolvedValue({ round: null, refused: 'The practice file must be private.' }) })); await flushPromises()
  expect(wrapper.get('.alert-warning.small[role="alert"]').text()).toBe('The practice file must be private.')
  expect(wrapper.find('fieldset').exists()).toBe(false)
  expect(wrapper.findAll('button').map(item => item.text())).not.toContain('Save my answers')
})
it('practice: a failed read preserves the waiting change and isolates the practice error', async () => {
  const wrapper = screen(Assistants, practiceBackend({ practiceRound: vi.fn().mockRejectedValue({ message: 'The practice round could not be read.' }), waitingChange: vi.fn().mockResolvedValue(waits) })); await flushPromises()
  expect(wrapper.get('.alert-danger.small').text()).toBe('The practice round could not be read.')
  expect(button(wrapper, 'Approve').attributes('disabled')).toBeUndefined()
  expect(button(wrapper, 'Decline').attributes('disabled')).toBeUndefined()
  expect(wrapper.text()).toContain(waitingChange.summary)
})
it('practice: a failed waiting-change read preserves the practice form', async () => {
  const wrapper = screen(Assistants, practiceBackend({ waitingChange: vi.fn().mockRejectedValue(new Error('private detail')) })); await flushPromises()
  expect(wrapper.findAll('fieldset')).toHaveLength(2)
  expect(wrapper.text()).toContain('Example has practice questions for you')
  expect(wrapper.text()).not.toContain('private detail')
})
it('practice: same-id focus reads preserve words and a missing round reports answered elsewhere', async () => {
  const backend = practiceBackend({ practiceRound: vi.fn().mockResolvedValueOnce(practiceView).mockResolvedValueOnce(practiceView).mockResolvedValue(noPractice) })
  const wrapper = screen(Assistants, backend); await flushPromises()
  await wrapper.get('fieldset input[value="words"]').setValue()
  await wrapper.get('textarea').setValue('Keep these words.')
  window.dispatchEvent(new Event('focus')); await flushPromises()
  expect(wrapper.get('textarea').element).toHaveProperty('value', 'Keep these words.')
  window.dispatchEvent(new Event('focus')); await flushPromises()
  expect(wrapper.text()).toContain('These practice questions were answered somewhere else.')
  expect(wrapper.find('fieldset').exists()).toBe(false)
})
it('practice: same id with different questions resets every choice and words', async () => {
  const redraft = { ...practiceRound, questions: [
    { ...practiceRound.questions[0]!, question: 'Choose a new first step.' },
    practiceRound.questions[1]!,
    { ...practiceRound.questions[0]!, n: 3, question: 'How should this finish?' },
  ] }
  const backend = practiceBackend({ practiceRound: vi.fn().mockResolvedValueOnce(practiceView).mockResolvedValue({ round: redraft, refused: null }) })
  const wrapper = screen(Assistants, backend); await flushPromises()
  const fields = wrapper.findAll('fieldset')
  await fields[0]!.get('input[value="b"]').setValue()
  await fields[1]!.get('input[value="words"]').setValue()
  await fields[1]!.get('textarea').setValue('Old words.')
  window.dispatchEvent(new Event('focus')); await flushPromises()
  expect(wrapper.findAll('legend').map(item => item.text())).toEqual(['1. Choose a new first step.', '2. What comes next?', '3. How should this finish?'])
  for (const field of wrapper.findAll('fieldset')) {
    expect(field.get('input[value="skip"]').element).toHaveProperty('checked', true)
  }
  expect(wrapper.find('textarea').exists()).toBe(false)
  await wrapper.findAll('fieldset')[1]!.get('input[value="words"]').setValue()
  expect(wrapper.get('textarea').element).toHaveProperty('value', '')
})
it('practice: a failed save followed by a failed re-read keeps the save error and answers', async () => {
  const backend = practiceBackend({
    answerPracticeRound: vi.fn().mockRejectedValue(new Error('private detail')),
    practiceRound: vi.fn().mockResolvedValueOnce(practiceView).mockRejectedValue({ message: 'The re-read failed.' }),
  })
  const wrapper = screen(Assistants, backend); await flushPromises()
  const fields = wrapper.findAll('fieldset')
  await fields[0]!.get('input[value="b"]').setValue()
  await fields[1]!.get('input[value="words"]').setValue()
  await fields[1]!.get('textarea').setValue('  Keep it short.  ')
  await button(wrapper, 'Save my answers').trigger('click'); await flushPromises()
  expect(backend.practiceRound).toHaveBeenCalledTimes(2)
  expect(wrapper.get('.alert-danger.small').text()).toBe("Voice couldn't save your answers. Try again.")
  expect(fields[0]!.get('input[value="b"]').element).toHaveProperty('checked', true)
  expect(fields[1]!.get('textarea').element).toHaveProperty('value', '  Keep it short.  ')
})
it('practice: a different round resets the choices and words', async () => {
  const backend = practiceBackend({ practiceRound: vi.fn().mockResolvedValueOnce(practiceView).mockResolvedValue({ round: { ...practiceRound, id: 'practice-2026-12-10' }, refused: null }) })
  const wrapper = screen(Assistants, backend); await flushPromises()
  await wrapper.get('fieldset input[value="words"]').setValue()
  await wrapper.get('textarea').setValue('Old words.')
  window.dispatchEvent(new Event('focus')); await flushPromises()
  expect(wrapper.get('fieldset input[value="skip"]').element).toHaveProperty('checked', true)
  await wrapper.get('fieldset input[value="words"]').setValue()
  expect(wrapper.get('textarea').element).toHaveProperty('value', '')
})
it('practice: partial refusal shows the returned warning line', async () => {
  const result = { kept: 0, refused: 1, unanswered: 1, line: '0 answers became tests, Voice refused 1, and 1 question had no answer.' }
  const wrapper = screen(Assistants, practiceBackend({ practiceRound: vi.fn().mockResolvedValueOnce(practiceView).mockResolvedValue(noPractice), answerPracticeRound: vi.fn().mockResolvedValue(result) })); await flushPromises()
  await wrapper.get('fieldset input[value="a"]').setValue()
  await button(wrapper, 'Save my answers').trigger('click'); await flushPromises()
  expect(wrapper.get('p.text-warning').text()).toBe(result.line)
})
it('practice: radio groups belong to their assistant and question', async () => {
  const wrapper = screen(Assistants, practiceBackend({ listAssistants: vi.fn().mockResolvedValue([assistant, { ...assistant, slug: 'another', name: 'Another' }]) })); await flushPromises()
  const names = wrapper.findAll('fieldset').map(field => field.get('input').attributes('name'))
  expect(new Set(names).size).toBe(4)
})
it('practice: drops stale reads started before saving', async () => {
  const read = deferred<typeof practiceView>()
  const backend = practiceBackend({ practiceRound: vi.fn().mockResolvedValueOnce(practiceView).mockReturnValueOnce(read.promise).mockResolvedValue(noPractice), answerPracticeRound: vi.fn().mockResolvedValue(practiceSaved) })
  const wrapper = screen(Assistants, backend); await flushPromises()
  window.dispatchEvent(new Event('focus'))
  await wrapper.get('fieldset input[value="a"]').setValue()
  await button(wrapper, 'Save my answers').trigger('click'); await flushPromises()
  read.resolve(practiceView); await flushPromises()
  expect(wrapper.get('p.text-success').text()).toBe(practiceSaved.line)
  expect(wrapper.find('fieldset').exists()).toBe(false)
})


it('shows other apps panels after roles and before the waiting change with permission', async () => {
  const permitted = { ...assistant, consent: { agreed: true, agreedOn: '2026-12-23' } }
  const backend = fakeBackend({ listAssistants: vi.fn().mockResolvedValue([permitted]), roles: vi.fn().mockResolvedValue(roleMap()), waitingChange: vi.fn().mockResolvedValue(waits) })
  const wrapper = screen(Assistants, backend); await flushPromises()
  expect(wrapper.findAll('h3').map(item => item.text())).toContain("Other apps' panels")
  expect(backend.otherPanels).toHaveBeenCalledExactlyOnceWith({ slug: 'example' })
  const text = wrapper.get('.list-group-item').text()
  expect(text.indexOf("Other apps' panels")).toBeGreaterThan(text.indexOf('RolesNew'))
  expect(text.indexOf("Other apps' panels")).toBeLessThan(text.indexOf('A change to Example waits for you'))
})
it('does not mount other apps panels without permission', async () => {
  const backend = fakeBackend({ listAssistants: vi.fn().mockResolvedValue([assistant]), otherPanels: vi.fn() })
  const wrapper = screen(Assistants, backend); await flushPromises()
  expect(wrapper.findAll('h3').map(item => item.text())).not.toContain("Other apps' panels")
  expect(backend.otherPanels).not.toHaveBeenCalled()
})
