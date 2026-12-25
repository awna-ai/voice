import { expect, it, vi } from 'vitest'
import { Channel, invoke } from '@tauri-apps/api/core'
import { tauriBackend } from './tauri-backend'

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
  Channel: class {
    onmessage: (message: unknown) => void = () => {}
  },
}))

it('asks for app_info and returns its answer', async () => {
  const answer = { version: '1.2.3', agents: [{ id: 'example', name: 'Example' }], keepsRunningInBackground: false }
  vi.mocked(invoke).mockResolvedValue(answer)
  expect(await tauriBackend.appInfo()).toEqual(answer)
  expect(invoke).toHaveBeenCalledExactlyOnceWith('app_info')
})

it.each([
  ['flightsStatus', 'flights_status'],
  ['flightsRuns', 'flights_runs'],
  ['flightsHeld', 'flights_held'],
  ['listAssistants', 'list_assistants'],
  ['consentText', 'consent_text'],
  ['claudeCheck', 'claude_check'],
  ['claudeSignInCancel', 'claude_sign_in_cancel'],
  ['claudeSignOut', 'claude_sign_out'],
  ['githubSignInStart', 'github_sign_in_start'],
  ['githubSignInFinish', 'github_sign_in_finish'],
  ['githubSignInCancel', 'github_sign_in_cancel'],
  ['githubSignOut', 'github_sign_out'],
  ['savedOnGithub', 'saved_on_github'],
  ['radioLinkAddress', 'radio_link_address'],
  ['radioStart', 'radio_start'],
  ['radioRestart', 'radio_restart'],
  ['radioPerson', 'radio_person'],
  ['radioShowLog', 'radio_show_log'],
] as const)('maps %s to its command', async (method, command) => {
  vi.mocked(invoke).mockClear().mockResolvedValue('answer')
  expect(tauriBackend[method]).toBeTypeOf('function')
  expect(await tauriBackend[method]()).toBe('answer')
  expect(invoke).toHaveBeenCalledExactlyOnceWith(command)
})
it.each([
  ['flightsHeldItem', 'flights_held_item', { room: 'desk', seq: 12 }],
  ['flightsApprove', 'flights_approve', { room: 'desk', seq: 12 }],
  ['flightsDecline', 'flights_decline', { room: 'desk', seq: 12 }],
  ['claudeSaveKey', 'claude_save_key', { apiKey: `sk-ant-api03-${'a'.repeat(40)}` }],
  ['claudeSignIn', 'claude_sign_in', { subscription: false }],
  ['claudeSignIn', 'claude_sign_in', { subscription: true }],
  ['findExisting', 'find_existing', { name: 'Ari' }],
  ['bringInAssistant', 'bring_in_assistant', { assistant: { name: 'Ari', pronouns: 'they/them', principal: 'Robin', principalPronouns: 'they/them' }, files: ['IDENTITY.md'] }],
  ['newAssistant', 'new_assistant', { name: 'Example', pronouns: 'they/them', principal: 'Sample', principalPronouns: 'they/them' }],
  ['showAssistantFolder', 'show_assistant_folder', { slug: 'example' }],
  ['otherPanels', 'other_panels', { slug: 'example' }],
  ['setOtherPanels', 'set_other_panels', { slug: 'example', on: true, dailyTurns: 27 }],
  ['agreeConsent', 'agree_consent', { slug: 'example' }],
  ['saveOptions', 'save_options', { slug: 'example' }],
  ['openLink', 'open_link', { link: 'githubSignup' }],
  ['saveChoose', 'save_choose', { slug: 'example', choice: 0, kind: 'github', name: 'example-assistant' }],
  ['savePush', 'save_push', { slug: 'example' }],
  ['openSaved', 'open_saved', { owner: 'example-owner', repo: 'ari-assistant', slug: 'ari' }],
  ['takeNewest', 'take_newest', { slug: 'ari' }],
  ['radioSetLinkAddress', 'radio_set_link_address', { address: '10.0.0.5' }],
  ['radioInvite', 'radio_invite', { slug: 'wren' }],
  ['radioSendHistory', 'radio_send_history', { slug: 'wren' }],
  ['radioTakeDeliveries', 'radio_take_deliveries', { slug: 'wren' }],
  ['radioHistoryStatus', 'radio_history_status', { slug: 'wren' }],
  ['radioJoin', 'radio_join', { slug: 'wren', code: 'rj1.example', name: 'Work laptop' }],
  ['radioName', 'radio_name', { name: 'Work laptop' }],
  ['radioCall', 'radio_call', { op: 'read', request: { room: 'desk' } }],
  ['claudeCodeStatus', 'claude_code_status', { slug: 'ari' }],
  ['turnOn', 'turn_on', { slug: 'ari' }],
  ['turnOff', 'turn_off', { slug: 'ari' }],
  ['claudeAiFiles', 'claude_ai_files', { slug: 'ari' }],
  ['makeClaudeAiFiles', 'make_claude_ai_files', { slug: 'ari' }],
  ['showClaudeAiFiles', 'show_claude_ai_files', { slug: 'ari' }],
  ['forgetPreview', 'forget_preview', { slug: 'ari' }],
  ['forget', 'forget', { slug: 'ari', files: 7 }],
] as const)('maps %s with a request argument', async (method, command, request) => {
  vi.mocked(invoke).mockClear().mockResolvedValue('answer')
  expect(tauriBackend[method]).toBeTypeOf('function')
  expect(await (tauriBackend[method] as (value: typeof request) => Promise<unknown>)(request)).toBe('answer')
  expect(invoke).toHaveBeenCalledExactlyOnceWith(command, { request })
})

it.each([
  ['claudeCodeFolders', 'claude_code_folders', { slug: 'example' }],
  ['chooseClaudeaiExport', 'choose_claudeai_export', { slug: 'example', folder: false }],
  ['claudeaiExportStatus', 'claudeai_export_status', { slug: 'example' }],
  ['listClaudeaiChats', 'list_claudeai_chats', { slug: 'example' }],
  ['markClaudeaiChats', 'mark_claudeai_chats', { slug: 'example', mine: true, uuids: ['one'], unmarked: false }],
  ['mergeHistories', 'merge_histories', { slug: 'example' }],
] as const)('maps history method %s with a request', async (method, command, request) => {
  vi.mocked(invoke).mockClear().mockResolvedValue('answer')
  // The row varies the method's request, so call through the shared invocation shape.
  expect(await (tauriBackend[method] as (value: typeof request) => Promise<unknown>)(request)).toBe('answer')
  expect(invoke).toHaveBeenCalledExactlyOnceWith(command, { request })
})
it.each([
  ['readClaudeCode', 'read_claude_code', { slug: 'example', dryRun: true }],
  ['readClaudeai', 'read_claudeai', { slug: 'example' }],
] as const)('maps %s with a progress channel whose messages reach the callback', async (method, command, request) => {
  const onProgress = vi.fn()
  vi.mocked(invoke).mockClear().mockResolvedValue('answer')
  expect(await (tauriBackend[method] as (value: typeof request, callback: typeof onProgress) => Promise<unknown>)(request, onProgress)).toBe('answer')
  expect(invoke).toHaveBeenCalledExactlyOnceWith(command, { request, onProgress: expect.any(Channel) })
  const args = vi.mocked(invoke).mock.calls[0]![1]
  if (!args || typeof args !== 'object' || !('onProgress' in args) || !(args.onProgress instanceof Channel)) {
    throw new Error('The read did not send a progress channel')
  }
  args.onProgress.onmessage({ done: 2, total: 5 })
  expect(onProgress).toHaveBeenCalledExactlyOnceWith({ done: 2, total: 5 })
})
it.each([
  ['stopBuild', 'stop_build', { slug: 'example' }],
  ['spendToday', 'spend_today', { slug: 'example' }],
  ['spendingLimit', 'spending_limit', { slug: 'example' }],
  ['setSpendingLimit', 'set_spending_limit', { slug: 'example', dailyUsd: 20, callUsd: 2.5 }],
  ['assistantProvider', 'assistant_provider', { slug: 'example' }],
  ['setAssistantProvider', 'set_assistant_provider', { slug: 'example', provider: 'self-hosted' }],
  ['interviewStatus', 'interview_status', { slug: 'example' }],
  ['draftInterview', 'draft_interview', { slug: 'example', replace: true }],
  ['saveInterviewAnswers', 'save_interview_answers', { slug: 'example', answers: [{ n: 1, picks: ['A'], ownWords: '' }] }],
  ['keepInterviewAnswers', 'keep_interview_answers', { slug: 'example' }],
] as const)('maps build method %s with a request', async (method, command, request) => {
  vi.mocked(invoke).mockClear().mockResolvedValue('answer')
  expect(await (tauriBackend[method] as (value: typeof request) => Promise<unknown>)(request)).toBe('answer')
  expect(invoke).toHaveBeenCalledExactlyOnceWith(command, { request })
})
it('buildAssistant passes a progress channel', async () => {
  const onProgress = vi.fn()
  vi.mocked(invoke).mockClear().mockResolvedValue('answer')
  expect(await tauriBackend.buildAssistant({ slug: 'example', noLimit: true }, onProgress)).toBe('answer')
  expect(invoke).toHaveBeenCalledExactlyOnceWith('build_assistant', { request: { slug: 'example', noLimit: true }, onProgress: expect.any(Channel) })
  const args = vi.mocked(invoke).mock.calls[0]![1] as { onProgress: Channel<unknown> }
  args.onProgress.onmessage({ line: 'Reading your history', spend: { spentUsd: 1, dailyCapUsd: 50, usage: null } })
  expect(onProgress).toHaveBeenCalledExactlyOnceWith({ line: 'Reading your history', spend: { spentUsd: 1, dailyCapUsd: 50, usage: null } })
})

it.each([
  ['showReport', 'show_report', { slug: 'example' }],
  ['reviewStatus', 'review_status', { slug: 'example' }],
  ['keepAnswer', 'keep_answer', { slug: 'example', area: 'Planning', situation: 'Choose a path', wanted: 'Keep it simple', assistantSaid: '' }],
  ['draftRefresh', 'draft_refresh', { slug: 'example' }],
  ['answerRefresh', 'answer_refresh', { slug: 'example', id: 'change-1', approve: true }],
  ['waitingChange', 'waiting_change', { slug: 'example' }],
  ['answerWaitingChange', 'answer_waiting_change', { slug: 'example', id: 'change-1', approve: true }],
  ['practiceRound', 'practice_round', { slug: 'example' }],
  ['answerPracticeRound', 'answer_practice_round', { slug: 'example', round: 'practice-2026-12-03', picks: [{ n: 1, letter: 'a' }], words: [{ n: 2, text: 'Brief.' }] }],
] as const)('maps review method %s with a request', async (method, command, request) => {
  vi.mocked(invoke).mockClear().mockResolvedValue('answer')
  expect(tauriBackend[method]).toBeTypeOf('function')
  expect(await (tauriBackend[method] as (value: typeof request) => Promise<unknown>)(request)).toBe('answer')
  expect(invoke).toHaveBeenCalledExactlyOnceWith(command, { request })
})
it('applyRefresh passes a progress channel whose messages reach the callback', async () => {
  const onProgress = vi.fn()
  const request = { slug: 'example', id: 'change-1' }
  vi.mocked(invoke).mockClear().mockResolvedValue('answer')
  expect(tauriBackend.applyRefresh).toBeTypeOf('function')
  expect(await tauriBackend.applyRefresh(request, onProgress)).toBe('answer')
  expect(invoke).toHaveBeenCalledExactlyOnceWith('apply_refresh', { request, onProgress: expect.any(Channel) })
  const args = vi.mocked(invoke).mock.calls[0]![1] as { onProgress: Channel<unknown> }
  const progress = { line: 'Testing it with the change on 2 tests.', spend: { spentUsd: 2, dailyCapUsd: 50, usage: null } }
  args.onProgress.onmessage(progress)
  expect(onProgress).toHaveBeenCalledExactlyOnceWith(progress)
})

it('maps listPanels to list_panels without arguments', async () => {
  const answer = [{ id: 'dl-20261030T120000Z-0a1b2c3d', question: 'Which path?', status: 'closed', round: 2 }]
  vi.mocked(invoke).mockClear().mockResolvedValue(answer)
  await expect(tauriBackend.listPanels()).resolves.toEqual(answer)
  expect(invoke).toHaveBeenCalledExactlyOnceWith('list_panels')
})

it.each([
  ['stopPanel', 'stop_panel'],
  ['panel', 'panel'],
] as const)('maps panel method %s with a request', async (method, command) => {
  const request = { id: 'dl-20261030T120000Z-0a1b2c3d' }
  vi.mocked(invoke).mockClear().mockResolvedValue('answer')
  await expect(tauriBackend[method](request)).resolves.toBe('answer')
  expect(invoke).toHaveBeenCalledExactlyOnceWith(command, { request })
})

it.each([
  ['convenePanel', 'convene_panel', { question: 'Which path?', background: '', kind: 'text', seats: ['pebble', 'quill'], timeBox: null }],
  ['resumePanel', 'resume_panel', { id: 'dl-20261030T120000Z-0a1b2c3d', steer: null, timeBox: '15m' }],
] as const)('maps panel method %s with a progress channel whose messages reach the callback', async (method, command, request) => {
  const onProgress = vi.fn()
  const answer = { id: 'dl-20261030T120000Z-0a1b2c3d', status: 'closed', outcome: 'agreed' }
  vi.mocked(invoke).mockClear().mockResolvedValue(answer)
  const call = tauriBackend[method] as (value: typeof request, callback: typeof onProgress) => Promise<unknown>
  await expect(call(request, onProgress)).resolves.toEqual(answer)
  expect(invoke).toHaveBeenCalledExactlyOnceWith(command, { request, onProgress: expect.any(Channel) })
  const args = vi.mocked(invoke).mock.calls[0]![1] as { onProgress: Channel<unknown> }
  const progress = { id: answer.id, round: 1, line: 'Pebble is considering the question.' }
  args.onProgress.onmessage(progress)
  expect(onProgress).toHaveBeenCalledExactlyOnceWith(progress)
})

it.each([
  ['listSkills', 'list_skills', { slug: 'example' }],
  ['agreeSkills', 'agree_skills', { slug: 'example', ids: ['claude:notes'] }],
  ['withdrawSkills', 'withdraw_skills', { slug: 'example', ids: ['claude:writing'] }],
  ['refreshSkills', 'refresh_skills', { slug: 'example' }],
] as const)('maps skills method %s with a request', async (method, command, request) => {
  vi.mocked(invoke).mockClear().mockResolvedValue('answer')
  expect(tauriBackend[method]).toBeTypeOf('function')
  expect(await (tauriBackend[method] as (value: typeof request) => Promise<unknown>)(request)).toBe('answer')
  expect(invoke).toHaveBeenCalledExactlyOnceWith(command, { request })
})

it.each([
  ['listPermissions', 'list_permissions', { slug: 'example' }],
  ['givePermission', 'give_permission', { slug: 'example', id: 'calendar.read', pastDays: 3, nextDays: 30 }],
  ['turnOffPermission', 'turn_off_permission', { slug: 'example', id: 'calendar.read' }],
  ['chooseCalendarExport', 'choose_calendar_export', { slug: 'example', folder: false }],
  ['auditLog', 'audit_log', { slug: 'example', last: 50 }],
  ['askAssistant', 'ask_assistant', { slug: 'example', question: 'Which day?', capabilities: [] }],
] as const)('maps permissions method %s with a request', async (method, command, request) => {
  vi.mocked(invoke).mockClear().mockResolvedValue('answer')
  expect(tauriBackend[method]).toBeTypeOf('function')
  expect(await (tauriBackend[method] as (value: typeof request) => Promise<unknown>)(request)).toBe('answer')
  expect(invoke).toHaveBeenCalledExactlyOnceWith(command, { request })
})

it('maps every role method to its command with the complete request', async () => {
  const slug = { slug: 'pebble' }
  const save = { slug: 'pebble', version: 'none', skillsDir: null, roles: [{ id: null, label: 'Writer', kinds: ['other'], skills: [] }], shared: [], taste: null }
  const taste = { slug: 'pebble', id: 'writer' }
  const calls = [
    ['roles', slug, () => tauriBackend.roles(slug)],
    ['suggest_roles', slug, () => tauriBackend.suggestRoles(slug)],
    ['save_roles', save, () => tauriBackend.saveRoles(save)],
    ['read_taste', taste, () => tauriBackend.readTaste(taste)],
    ['show_taste_file', taste, () => tauriBackend.showTasteFile(taste)],
  ] as const
  for (const [command, request, call] of calls) {
    vi.mocked(invoke).mockClear().mockResolvedValue('answer')
    expect(await call()).toBe('answer')
    expect(invoke).toHaveBeenCalledExactlyOnceWith(command, { request })
  }
})
