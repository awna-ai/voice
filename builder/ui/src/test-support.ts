import type { OtherPanels } from './types/generated/OtherPanels'
import type { Roles } from './types/generated/Roles'
import type { PanelDetail } from './types/generated/PanelDetail'
import { readdirSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { mount } from '@vue/test-utils'
import { afterEach, vi } from 'vitest'
import { backendKey, type Backend } from './backend'
import type { Assistant } from './types/generated/Assistant'
import type { SaveOptions } from './types/generated/SaveOptions'

export const assistant: Assistant = { slug: 'example', name: 'Example', principal: 'Sample', consent: { agreed: false, agreedOn: null } }
export const panelDetail: PanelDetail = {
  summary: {
    id: 'dl-20261030T120000Z-0a1b2c3d', question: 'Which path should we take?', readOnly: false,
    status: 'closed', round: 2, outcome: 'agreed', updatedAt: '2026-10-30T12:00:00Z',
  },
  kind: 'text', seats: ['Pebble', 'Quill'], timeBox: null, asked: false, rounds: [], leftOut: null,
  result: { outcome: 'agreed', answerText: 'Take the shorter path.', answerItems: [], groups: [], dissent: [], markdown: '**Their answer**\nTake the shorter path.' },
}
export const saveOptions: SaveOptions = {
  choices: [
    { kind: 'github', label: 'A new private GitHub repo' },
    { kind: 'local', label: 'This computer only' },
  ],
  selected: 0,
  note: 'A free GitHub account lets you keep a private copy.',
  chosen: null,
  signedIn: false,
  suggestedName: 'example-assistant',
  memberComputer: null,
}
export function fakeBackend(overrides: Partial<Backend> = {}): Backend {
  const otherPanels: OtherPanels = { on: false, dailyTurns: 20, chosen: false, answering: false, turnsToday: 0, lastDay: null, askedWhileOff: 0, missedAtLimit: 0, missed: 0, lastMissed: null, problem: null }
  const roles: Roles = { hasMap: false, skillsDir: null, roles: [], shared: [], check: { passed: false, problems: [], kinds: 0, skills: 0, shared: 0, skillsFolder: 'none' }, skillsOnComputer: [], kinds: [], version: 'none', editable: true, notEditable: null }
  const reviewStatus = { built: false, areas: [], tests: { waiting: 0, inUse: 0, retired: 0 }, byArea: [], change: null }
  return {
    askAssistant: vi.fn().mockResolvedValue({ answer: '', said: '' }),
    listPermissions: vi.fn().mockResolvedValue({ permissions: [], calendar: null, calendarProblem: null }),
    givePermission: vi.fn().mockResolvedValue({ permissions: { permissions: [], calendar: null, calendarProblem: null }, said: '' }),
    turnOffPermission: vi.fn().mockResolvedValue({ permissions: { permissions: [], calendar: null, calendarProblem: null }, said: '' }),
    chooseCalendarExport: vi.fn().mockResolvedValue(null),
    auditLog: vi.fn().mockResolvedValue({ lines: [], unreadable: 0, older: false }),
    roles: vi.fn().mockResolvedValue(roles),
    suggestRoles: vi.fn().mockResolvedValue(roles),
    saveRoles: vi.fn().mockResolvedValue(roles),
    readTaste: vi.fn().mockResolvedValue({ text: '', version: '' }),
    showTasteFile: vi.fn().mockResolvedValue(undefined),
    listSkills: vi.fn().mockResolvedValue({ skills: [], notes: [] }),
    agreeSkills: vi.fn().mockResolvedValue({ skills: [], notes: [] }),
    withdrawSkills: vi.fn().mockResolvedValue({ skills: { skills: [], notes: [] }, mirror: 'notThere' }),
    refreshSkills: vi.fn().mockResolvedValue({ lines: [], copied: 0, agreed: 0, waiting: 0, new: 0, updated: 0, unchanged: 0, removed: 0 }),
    convenePanel: vi.fn().mockResolvedValue({ id: panelDetail.summary.id, status: 'closed', outcome: 'agreed' }),
    resumePanel: vi.fn().mockResolvedValue({ id: panelDetail.summary.id, status: 'closed', outcome: 'agreed' }),
    stopPanel: vi.fn().mockResolvedValue(undefined),
    listPanels: vi.fn().mockResolvedValue([]),
    panel: vi.fn().mockResolvedValue(panelDetail),
    showReport: vi.fn().mockResolvedValue({ report: null, unreadable: false, growth: null }),
    reviewStatus: vi.fn().mockResolvedValue(reviewStatus),
    keepAnswer: vi.fn().mockResolvedValue(reviewStatus),
    draftRefresh: vi.fn().mockResolvedValue({ change: null, spend: { spentUsd: 0, dailyCapUsd: 50, usage: null } }),
    answerRefresh: vi.fn().mockResolvedValue(reviewStatus),
    waitingChange: vi.fn().mockResolvedValue({ change: null, closed: null, refused: null }),
    answerWaitingChange: vi.fn().mockResolvedValue({ change: null, closed: null, refused: null }),
    practiceRound: vi.fn().mockResolvedValue({ round: null, refused: null }),
    answerPracticeRound: vi.fn().mockResolvedValue({ kept: 0, refused: 0, unanswered: 0, line: '' }),
    applyRefresh: vi.fn().mockResolvedValue({ kept: true, reason: 'Every test passed.', spend: { spentUsd: 0, dailyCapUsd: 50, usage: null } }),
    appInfo: vi.fn().mockResolvedValue({ version: '1.2.3', agents: [], keepsRunningInBackground: false }),
    listAssistants: vi.fn().mockResolvedValue([]),
    newAssistant: vi.fn().mockResolvedValue(assistant),
    bringInAssistant: vi.fn().mockResolvedValue({ assistant, backup: null, files: [] }),
    findExisting: vi.fn().mockResolvedValue({ found: false, lines: [], canBringIn: false, files: [] }),
    showAssistantFolder: vi.fn().mockResolvedValue(undefined),
    consentText: vi.fn().mockResolvedValue(consentText),
    agreeConsent: vi.fn().mockResolvedValue({ agreed: true, agreedOn: '2026-10-25' }),
    claudeCheck: vi.fn().mockResolvedValue({ ready: true, subscription: false, message: 'Claude Code is ready.', note: null, canSignIn: false, canSignInWithSubscription: false, consoleTakesKey: false }),
    claudeSaveKey: vi.fn().mockResolvedValue({ ready: true, subscription: false, message: 'Claude Code is ready.', note: null, canSignIn: false, canSignInWithSubscription: false, consoleTakesKey: true }),
    claudeSignIn: vi.fn().mockResolvedValue({ ready: true, subscription: false, message: 'Claude Code is ready.', note: null, canSignIn: false, canSignInWithSubscription: false, consoleTakesKey: false }),
    claudeSignInCancel: vi.fn().mockResolvedValue(undefined),
    claudeSignOut: vi.fn().mockResolvedValue({ ready: false, subscription: false, message: 'Sign in for Voice.', note: null, canSignIn: true, canSignInWithSubscription: false, consoleTakesKey: false }),
    saveOptions: vi.fn().mockResolvedValue(saveOptions),
    openLink: vi.fn().mockResolvedValue(undefined),
    githubSignInStart: vi.fn().mockResolvedValue({ userCode: 'ABCD-EFGH' }),
    githubSignInFinish: vi.fn().mockResolvedValue({ message: 'You are signed in to GitHub.' }),
    githubSignInCancel: vi.fn().mockResolvedValue(undefined),
    githubSignOut: vi.fn().mockResolvedValue({ message: 'You are signed out of GitHub.' }),
    saveChoose: vi.fn().mockResolvedValue({ message: 'Your choice is kept.' }),
    savePush: vi.fn().mockResolvedValue({ message: 'Your copy is saved.' }),
    savedOnGithub: vi.fn().mockResolvedValue({ signedIn: false, items: [] }),
    openSaved: vi.fn().mockResolvedValue({ assistant, backup: null, message: 'Opened Example from example-owner/example-assistant.' }),
    takeNewest: vi.fn().mockResolvedValue({ assistant, changed: 0, message: 'Example is already the newest version saved in example-owner/example-assistant.' }),
    radioLinkAddress: vi.fn().mockResolvedValue({ port: 7341, addresses: ['10.0.0.5'], computerName: 'Studio desktop' }),
    radioSetLinkAddress: vi.fn().mockResolvedValue({ port: 7341, addresses: ['10.0.0.5'], computerName: 'Studio desktop' }),
    radioInvite: vi.fn().mockResolvedValue({ code: 'rj1.example', expiresAt: 0, port: 7341, addresses: ['10.0.0.5'], recoveryFile: null }),
    radioJoin: vi.fn().mockResolvedValue({ fleet: 'voice', computerName: 'Work laptop', unnamed: null }),
    radioName: vi.fn().mockResolvedValue(undefined),
    radioSendHistory: vi.fn().mockResolvedValue({ to: 'Studio', at: 0, bytes: 0 }),
    radioTakeDeliveries: vi.fn().mockResolvedValue({ taken: 0, refused: 0, computers: [] }),
    radioHistoryStatus: vi.fn().mockResolvedValue({ pending: false, lastSent: null, computers: [] }),
    radioStart: vi.fn().mockResolvedValue(undefined),
    radioRestart: vi.fn().mockResolvedValue(undefined),
    radioPerson: vi.fn().mockResolvedValue('Robin Vale'),
    radioCall: vi.fn().mockRejectedValue({ message: "Radio isn't running on this computer." }),
    radioShowLog: vi.fn().mockResolvedValue(undefined),
    claudeCodeFolders: vi.fn().mockResolvedValue({ found: false, folders: [] }),
    readClaudeCode: vi.fn().mockResolvedValue({ questions: 0, heldOut: 0, messages: 0, privateLeftOut: 0, unreadable: 0, first: null, last: null }),
    chooseClaudeaiExport: vi.fn().mockResolvedValue(null),
    claudeaiExportStatus: vi.fn().mockResolvedValue(null),
    listClaudeaiChats: vi.fn().mockResolvedValue({ chats: [], mine: 0, notMine: 0, unmarked: 0 }),
    markClaudeaiChats: vi.fn().mockResolvedValue({ chats: [], mine: 0, notMine: 0, unmarked: 0 }),
    readClaudeai: vi.fn().mockResolvedValue({ chats: 0, messages: 0, privateLeftOut: 0 }),
    mergeHistories: vi.fn().mockResolvedValue({ questions: 0, heldOut: 0, messages: 0, duplicates: 0, privateLeftOut: 0 }),
    claudeCodeStatus: vi.fn().mockResolvedValue({ state: 'off', onName: null, onSlug: null, outOfDate: false, changed: false, oldOne: null }),
    turnOn: vi.fn().mockResolvedValue({ message: 'Ari is on.' }),
    turnOff: vi.fn().mockResolvedValue({ message: 'Ari is off.' }),
    claudeAiFiles: vi.fn().mockResolvedValue({ files: [] }),
    makeClaudeAiFiles: vi.fn().mockResolvedValue({ files: ['instructions.md', 'decisions-scope.md'] }),
    showClaudeAiFiles: vi.fn().mockResolvedValue(undefined),
    forgetPreview: vi.fn().mockResolvedValue({ files: 0 }),
    forget: vi.fn().mockResolvedValue({ message: 'Deleted 7 files.' }),
    buildAssistant: vi.fn<Backend['buildAssistant']>().mockResolvedValue({ answered: 2, heldOut: 0, tested: true, spend: { spentUsd: 1, dailyCapUsd: 50, usage: null } }),
    stopBuild: vi.fn().mockResolvedValue(undefined),
    spendToday: vi.fn().mockResolvedValue({ spentUsd: 0, dailyCapUsd: 50, usage: null }),
    spendingLimit: vi.fn().mockResolvedValue({ dailyUsd: 50, callUsd: 5 }),
    setSpendingLimit: vi.fn().mockImplementation(async request => ({ dailyUsd: request.dailyUsd, callUsd: request.callUsd })),
    otherPanels: vi.fn().mockResolvedValue(otherPanels),
    setOtherPanels: vi.fn<Backend['setOtherPanels']>().mockImplementation(async request => ({ ...otherPanels, on: request.on, dailyTurns: request.dailyTurns, chosen: true })),
    assistantProvider: vi.fn().mockResolvedValue({ chosen: null, inUse: 'claude-code', server: null, command: null }),
    setAssistantProvider: vi.fn().mockImplementation(async request => ({ chosen: request.provider, inUse: request.provider, server: null, command: null })),
    interviewStatus: vi.fn().mockResolvedValue({ answered: 0, thinBelow: 150, thinKinds: [], questions: [], answers: [], kept: false }),
    draftInterview: vi.fn().mockResolvedValue({ answered: 0, thinBelow: 150, thinKinds: [], questions: [], answers: [], kept: false }),
    saveInterviewAnswers: vi.fn().mockResolvedValue({ answered: 0, thinBelow: 150, thinKinds: [], questions: [], answers: [], kept: false }),
    keepInterviewAnswers: vi.fn().mockResolvedValue({ kept: 2, unanswered: 18, privateLeftOut: 1 }),
    flightsStatus: vi.fn().mockResolvedValue({ running: null, waiting: 0, held: 0, version: '1' }),
    flightsRuns: vi.fn().mockResolvedValue([]),
    flightsHeld: vi.fn().mockResolvedValue([]),
    flightsHeldItem: vi.fn().mockRejectedValue({ message: "That result isn't held any more. Refresh to see what is." }),
    flightsApprove: vi.fn().mockResolvedValue({ outcome: 'posted', link: null }),
    flightsDecline: vi.fn().mockResolvedValue({}),
    ...overrides,
  }
}
const wrappers: ReturnType<typeof mount>[] = []
afterEach(() => { wrappers.splice(0).forEach(wrapper => wrapper.unmount()) })
export function screen<T extends Parameters<typeof mount>[0]>(component: T, backend?: Backend, props?: object): ReturnType<typeof mount<T>>
export function screen(component: Parameters<typeof mount>[0], backend = fakeBackend(), props = {}) {
  const wrapper = mount(component, { props, global: { provide: { [backendKey]: backend } } })
  wrappers.push(wrapper)
  return wrapper
}
export function deferred<T>() {
  let resolve!: (value: T) => void
  let reject!: (reason: unknown) => void
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no })
  return { promise, resolve, reject }
}
export function button(wrapper: ReturnType<typeof mount>, text: string) {
  const result = wrapper.findAll('button').find(item => item.text() === text)
  if (!result) throw new Error(`Missing button: ${text}`)
  return result
}

export const consentText = {
  "version": 1,
  "title": "Before Voice reads anything",
  "sections": [
    {
      "heading": "What it reads",
      "lines": [
        "The messages you typed to Claude Code on this computer, including your answers to its questions.",
        "Your claude.ai chats, only if you download them and add them yourself."
      ]
    },
    {
      "heading": "What stays on this computer",
      "lines": [
        "Your history, and everything Voice makes from it, stays in your Claude folder on this computer.",
        "It leaves out messages that look private, such as health, family, legal or money matters and account numbers. It can miss some."
      ]
    },
    {
      "heading": "What goes to Claude",
      "lines": [
        "To build your assistant, Voice sends parts of your history to Claude through your own Claude Code, signed in to your own Claude account. The terms of your Claude account apply, as they do to anything else you send through Claude Code.",
        "This uses your own Claude plan's usage, and a build can use a lot of it. Voice stops for the day when it reaches a daily limit, and you can stop it at any time."
      ]
    },
    {
      "heading": "Nothing else",
      "lines": [
        "Voice sends nothing anywhere else. A copy goes to GitHub only if you choose that later.",
        "You can change your mind: Forget deletes the history it read and everything it made from it."
      ]
    }
  ]
}

export const source = dirname(fileURLToPath(import.meta.url))
export function files(folder: string): string[] {
  return readdirSync(folder, { withFileTypes: true }).flatMap(entry => {
    const path = join(folder, entry.name)
    return entry.isDirectory() ? files(path) : [path]
  })
}
