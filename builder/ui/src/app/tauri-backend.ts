import type { OtherPanels } from '../types/generated/OtherPanels'
import type { FlightsStatus } from '../types/generated/FlightsStatus'
import type { FlightRun } from '../types/generated/FlightRun'
import type { HeldSummary } from '../types/generated/HeldSummary'
import type { HeldDetail } from '../types/generated/HeldDetail'
import type { Approved } from '../types/generated/Approved'
import type { Declined } from '../types/generated/Declined'
import type { PracticeRoundView } from '../types/generated/PracticeRoundView'
import type { PracticeAnswered } from '../types/generated/PracticeAnswered'
import type { Roles } from '../types/generated/Roles'
import type { TasteText } from '../types/generated/TasteText'
import type { WaitingChangeView } from '../types/generated/WaitingChangeView'
import type { Sent } from '../types/generated/Sent'
import type { Taken } from '../types/generated/Taken'
import type { HistoryStatus } from '../types/generated/HistoryStatus'
import type { LinkAddress } from '../types/generated/LinkAddress'
import type { Invite } from '../types/generated/Invite'
import type { Joined } from '../types/generated/Joined'
import type { SavedOnGithub } from '../types/generated/SavedOnGithub'
import type { OpenSavedRequest } from '../types/generated/OpenSavedRequest'
import type { OpenedSaved } from '../types/generated/OpenedSaved'
import type { TookNewest } from '../types/generated/TookNewest'
import type { BuildRequest } from '../types/generated/BuildRequest'
import type { AskAnswer } from '../types/generated/AskAnswer'
import type { Permissions } from '../types/generated/Permissions'
import type { PermissionsChanged } from '../types/generated/PermissionsChanged'
import type { CalendarExport } from '../types/generated/CalendarExport'
import type { AuditLog } from '../types/generated/AuditLog'
import type { Skills } from '../types/generated/Skills'
import type { SkillsWithdrawn } from '../types/generated/SkillsWithdrawn'
import type { SkillsRefreshed } from '../types/generated/SkillsRefreshed'
import type { PanelProgress } from '../types/generated/PanelProgress'
import type { PanelRan } from '../types/generated/PanelRan'
import type { PanelSummary } from '../types/generated/PanelSummary'
import type { PanelDetail } from '../types/generated/PanelDetail'
import type { ReportView } from '../types/generated/ReportView'
import type { ReviewStatus } from '../types/generated/ReviewStatus'
import type { RefreshDrafted } from '../types/generated/RefreshDrafted'
import type { RefreshApplied } from '../types/generated/RefreshApplied'
import type { TurnOnRequest } from '../types/generated/TurnOnRequest'
import type { ClaudeCodeStatus } from '../types/generated/ClaudeCodeStatus'
import type { ClaudeAiFiles } from '../types/generated/ClaudeAiFiles'
import type { ForgetPreview } from '../types/generated/ForgetPreview'
import type { ProviderSetting } from '../types/generated/ProviderSetting'
import type { SpendingLimit } from '../types/generated/SpendingLimit'
import type { Spend } from '../types/generated/Spend'
import type { BuildProgress } from '../types/generated/BuildProgress'
import type { BuildDone } from '../types/generated/BuildDone'
import type { InterviewStatus } from '../types/generated/InterviewStatus'
import type { InterviewKept } from '../types/generated/InterviewKept'
import { Channel, invoke } from '@tauri-apps/api/core'
import type { Backend } from '../backend'
import type { AppInfo } from '../types/generated/AppInfo'
import type { ExistingAssistant } from '../types/generated/ExistingAssistant'
import type { BroughtIn } from '../types/generated/BroughtIn'
import type { Assistant } from '../types/generated/Assistant'
import type { ConsentText } from '../types/generated/ConsentText'
import type { Consent } from '../types/generated/Consent'
import type { ClaudeStatus } from '../types/generated/ClaudeStatus'
import type { SaveOptions } from '../types/generated/SaveOptions'
import type { SignInCode } from '../types/generated/SignInCode'
import type { Said } from '../types/generated/Said'
import type { ClaudeCodeFolders } from '../types/generated/ClaudeCodeFolders'
import type { ReadProgress } from '../types/generated/ReadProgress'
import type { ReadCounts } from '../types/generated/ReadCounts'
import type { ExportStatus } from '../types/generated/ExportStatus'
import type { ChatList } from '../types/generated/ChatList'
import type { ClaudeaiCounts } from '../types/generated/ClaudeaiCounts'
import type { MergeCounts } from '../types/generated/MergeCounts'

export const tauriBackend: Backend = {
  flightsStatus: () => invoke<FlightsStatus>('flights_status'),
  flightsRuns: () => invoke<FlightRun[]>('flights_runs'),
  flightsHeld: () => invoke<HeldSummary[]>('flights_held'),
  flightsHeldItem: request => invoke<HeldDetail>('flights_held_item', { request }),
  flightsApprove: request => invoke<Approved>('flights_approve', { request }),
  flightsDecline: request => invoke<Declined>('flights_decline', { request }),
  askAssistant: request => invoke<AskAnswer>('ask_assistant', { request }),
  listPermissions: request => invoke<Permissions>('list_permissions', { request }),
  givePermission: request => invoke<PermissionsChanged>('give_permission', { request }),
  turnOffPermission: request => invoke<PermissionsChanged>('turn_off_permission', { request }),
  chooseCalendarExport: request => invoke<CalendarExport | null>('choose_calendar_export', { request }),
  auditLog: request => invoke<AuditLog>('audit_log', { request }),
  roles: request => invoke<Roles>('roles', { request }),
  suggestRoles: request => invoke<Roles>('suggest_roles', { request }),
  saveRoles: request => invoke<Roles>('save_roles', { request }),
  readTaste: request => invoke<TasteText>('read_taste', { request }),
  showTasteFile: request => invoke<void>('show_taste_file', { request }),
  listSkills: request => invoke<Skills>('list_skills', { request }),
  agreeSkills: request => invoke<Skills>('agree_skills', { request }),
  withdrawSkills: request => invoke<SkillsWithdrawn>('withdraw_skills', { request }),
  refreshSkills: request => invoke<SkillsRefreshed>('refresh_skills', { request }),
  convenePanel: (request, onProgress) => {
    const channel = new Channel<PanelProgress>()
    channel.onmessage = onProgress
    return invoke<PanelRan>('convene_panel', { request, onProgress: channel })
  },
  resumePanel: (request, onProgress) => {
    const channel = new Channel<PanelProgress>()
    channel.onmessage = onProgress
    return invoke<PanelRan>('resume_panel', { request, onProgress: channel })
  },
  stopPanel: request => invoke<void>('stop_panel', { request }),
  listPanels: () => invoke<PanelSummary[]>('list_panels'),
  panel: request => invoke<PanelDetail>('panel', { request }),
  showReport: request => invoke<ReportView>('show_report', { request }),
  reviewStatus: request => invoke<ReviewStatus>('review_status', { request }),
  keepAnswer: request => invoke<ReviewStatus>('keep_answer', { request }),
  draftRefresh: request => invoke<RefreshDrafted>('draft_refresh', { request }),
  answerRefresh: request => invoke<ReviewStatus>('answer_refresh', { request }),
  waitingChange: request => invoke<WaitingChangeView>('waiting_change', { request }),
  answerWaitingChange: request => invoke<WaitingChangeView>('answer_waiting_change', { request }),
  practiceRound: request => invoke<PracticeRoundView>('practice_round', { request }),
  answerPracticeRound: request => invoke<PracticeAnswered>('answer_practice_round', { request }),
  applyRefresh: (request, onProgress) => {
    const channel = new Channel<BuildProgress>()
    channel.onmessage = onProgress
    return invoke<RefreshApplied>('apply_refresh', { request, onProgress: channel })
  },
  buildAssistant: (request: BuildRequest, onProgress) => {
    const channel = new Channel<BuildProgress>()
    channel.onmessage = onProgress
    return invoke<BuildDone>('build_assistant', { request, onProgress: channel })
  },
  stopBuild: request => invoke<void>('stop_build', { request }),
  spendToday: request => invoke<Spend>('spend_today', { request }),
  spendingLimit: request => invoke<SpendingLimit>('spending_limit', { request }),
  setSpendingLimit: request => invoke<SpendingLimit>('set_spending_limit', { request }),
  otherPanels: request => invoke<OtherPanels>('other_panels', { request }),
  setOtherPanels: request => invoke<OtherPanels>('set_other_panels', { request }),
  assistantProvider: request => invoke<ProviderSetting>('assistant_provider', { request }),
  setAssistantProvider: request => invoke<ProviderSetting>('set_assistant_provider', { request }),
  interviewStatus: request => invoke<InterviewStatus>('interview_status', { request }),
  draftInterview: request => invoke<InterviewStatus>('draft_interview', { request }),
  saveInterviewAnswers: request => invoke<InterviewStatus>('save_interview_answers', { request }),
  keepInterviewAnswers: request => invoke<InterviewKept>('keep_interview_answers', { request }),
  appInfo: () => invoke<AppInfo>('app_info'),
  listAssistants: () => invoke<Assistant[]>('list_assistants'),
  newAssistant: request => invoke<Assistant>('new_assistant', { request }),
  findExisting: request => invoke<ExistingAssistant>('find_existing', { request }),
  bringInAssistant: request => invoke<BroughtIn>('bring_in_assistant', { request }),
  showAssistantFolder: request => invoke<void>('show_assistant_folder', { request }),
  consentText: () => invoke<ConsentText>('consent_text'),
  agreeConsent: request => invoke<Consent>('agree_consent', { request }),
  claudeCheck: () => invoke<ClaudeStatus>('claude_check'),
  claudeSaveKey: request => invoke<ClaudeStatus>('claude_save_key', { request }),
  claudeSignIn: request => invoke<ClaudeStatus>('claude_sign_in', { request }),
  claudeSignInCancel: () => invoke<void>('claude_sign_in_cancel'),
  claudeSignOut: () => invoke<ClaudeStatus>('claude_sign_out'),
  saveOptions: request => invoke<SaveOptions>('save_options', { request }),
  openLink: request => invoke<void>('open_link', { request }),
  githubSignInStart: () => invoke<SignInCode>('github_sign_in_start'),
  githubSignInFinish: () => invoke<Said>('github_sign_in_finish'),
  githubSignInCancel: () => invoke<void>('github_sign_in_cancel'),
  githubSignOut: () => invoke<Said>('github_sign_out'),
  saveChoose: request => invoke<Said>('save_choose', { request }),
  savePush: request => invoke<Said>('save_push', { request }),
  savedOnGithub: () => invoke<SavedOnGithub>('saved_on_github'),
  openSaved: request => invoke<OpenedSaved>('open_saved', { request }),
  takeNewest: request => invoke<TookNewest>('take_newest', { request }),
  radioLinkAddress: () => invoke<LinkAddress>('radio_link_address'),
  radioSetLinkAddress: request => invoke<LinkAddress>('radio_set_link_address', { request }),
  radioInvite: request => invoke<Invite>('radio_invite', { request }),
  radioJoin: request => invoke<Joined>('radio_join', { request }),
  radioName: request => invoke<void>('radio_name', { request }),
  radioSendHistory: request => invoke<Sent>('radio_send_history', { request }),
  radioTakeDeliveries: request => invoke<Taken>('radio_take_deliveries', { request }),
  radioHistoryStatus: request => invoke<HistoryStatus>('radio_history_status', { request }),
  radioStart: () => invoke<void>('radio_start'),
  radioRestart: () => invoke<void>('radio_restart'),
  radioPerson: () => invoke<string>('radio_person'),
  radioCall: request => invoke<unknown>('radio_call', { request }),
  radioShowLog: () => invoke<void>('radio_show_log'),
  claudeCodeFolders: request => invoke<ClaudeCodeFolders>('claude_code_folders', { request }),
  readClaudeCode: (request, onProgress) => {
    const channel = new Channel<ReadProgress>()
    channel.onmessage = onProgress
    return invoke<ReadCounts>('read_claude_code', { request, onProgress: channel })
  },
  chooseClaudeaiExport: request => invoke<ExportStatus | null>('choose_claudeai_export', { request }),
  claudeaiExportStatus: request => invoke<ExportStatus | null>('claudeai_export_status', { request }),
  listClaudeaiChats: request => invoke<ChatList>('list_claudeai_chats', { request }),
  markClaudeaiChats: request => invoke<ChatList>('mark_claudeai_chats', { request }),
  readClaudeai: (request, onProgress) => {
    const channel = new Channel<ReadProgress>()
    channel.onmessage = onProgress
    return invoke<ClaudeaiCounts>('read_claudeai', { request, onProgress: channel })
  },
  mergeHistories: request => invoke<MergeCounts>('merge_histories', { request }),
  claudeCodeStatus: request => invoke<ClaudeCodeStatus>('claude_code_status', { request }),
  turnOn: (request: TurnOnRequest) => invoke<Said>('turn_on', { request }),
  turnOff: request => invoke<Said>('turn_off', { request }),
  claudeAiFiles: request => invoke<ClaudeAiFiles>('claude_ai_files', { request }),
  makeClaudeAiFiles: request => invoke<ClaudeAiFiles>('make_claude_ai_files', { request }),
  showClaudeAiFiles: request => invoke<void>('show_claude_ai_files', { request }),
  forgetPreview: request => invoke<ForgetPreview>('forget_preview', { request }),
  forget: request => invoke<Said>('forget', { request }),
}
