//! Every request DTO must also carry `#[serde(deny_unknown_fields)]`.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct OtherPanelsRequest {
    pub slug: String,
    pub on: bool,
    pub daily_turns: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OtherPanels {
    pub on: bool,
    pub daily_turns: u32,
    pub chosen: bool,
    pub answering: bool,
    pub turns_today: u32,
    pub last_day: Option<String>,
    pub asked_while_off: u32,
    pub missed_at_limit: u32,
    pub missed: u32,
    pub last_missed: Option<String>,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Roles {
    pub has_map: bool,
    pub skills_dir: Option<String>,
    pub roles: Vec<Role>,
    pub shared: Vec<SharedSkill>,
    pub check: RolesCheck,
    pub skills_on_computer: Vec<String>,
    pub kinds: Vec<String>,
    pub version: String,
    pub editable: bool,
    pub not_editable: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Role {
    pub id: String,
    pub label: String,
    pub kinds: Vec<String>,
    pub skills: Vec<String>,
    pub taste: Option<Taste>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Taste {
    pub file: String,
    #[ts(type = "number")]
    pub bytes: u64,
    pub changed_on: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct SharedSkill {
    pub skill: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RolesCheck {
    pub passed: bool,
    pub problems: Vec<RolesProblem>,
    pub kinds: u32,
    pub skills: u32,
    pub shared: u32,
    pub skills_folder: SkillsFolder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum RolesProblem {
    UnownedCategory {
        category: String,
    },
    CategoryOwnedTwice {
        category: String,
        ids: Vec<String>,
    },
    UnknownCategory {
        id: String,
        category: String,
    },
    SkillOwnedTwice {
        skill: String,
        ids: Vec<String>,
    },
    SkillOwnedAndShared {
        skill: String,
        ids: Vec<String>,
    },
    ListedTwice {
        id: String,
        field: String,
        value: String,
    },
    UnownedSkill {
        skill: String,
    },
    NoSkillsFolder {
        name: String,
        path: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SkillsFolder {
    Checked,
    None,
    NotChecked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct SaveRolesRequest {
    pub slug: String,
    pub version: String,
    pub skills_dir: Option<String>,
    pub roles: Vec<RoleInput>,
    pub shared: Vec<SharedSkill>,
    pub taste: Option<TasteInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct RoleInput {
    pub id: Option<String>,
    pub label: String,
    pub kinds: Vec<String>,
    pub skills: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct TasteInput {
    pub version: String,
    pub id: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct TasteRequest {
    pub slug: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TasteText {
    pub version: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppInfo {
    pub version: String,
    pub agents: Vec<AgentInfo>,
    pub keeps_running_in_background: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AgentInfo {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Failure {
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Assistant {
    pub slug: String,
    pub name: String,
    pub principal: String,
    pub consent: Consent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Consent {
    pub agreed: bool,
    pub agreed_on: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConsentText {
    pub version: u32,
    pub title: String,
    pub sections: Vec<ConsentSection>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConsentSection {
    pub heading: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct NewAssistantRequest {
    pub name: String,
    pub pronouns: String,
    pub principal: String,
    pub principal_pronouns: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct SlugRequest {
    pub slug: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct BuildRequest {
    pub slug: String,
    #[serde(default)]
    pub no_limit: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct FindExistingRequest {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExistingAssistant {
    pub files: Vec<OldFile>,
    pub found: bool,
    pub can_bring_in: bool,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClaudeStatus {
    /// Claude Code is ready and signed in with a Claude subscription (testers' builds only): the
    /// screen shows no daily limit and no dollars.
    pub subscription: bool,
    pub ready: bool,
    pub message: String,
    pub note: Option<String>,
    /// Claude Code is here and runs but isn't signed in, so the screen offers Console sign-in.
    pub can_sign_in: bool,
    /// The screen also offers the testers' subscription sign-in; true only when can_sign_in
    /// and the build has the feature.
    pub can_sign_in_with_subscription: bool,
    /// The Console sign-in on this computer is an API key the person pastes (a Mac), so the
    /// screen shows a key field instead of the Console button.
    pub console_takes_key: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ClaudeSignInRequest {
    pub subscription: bool,
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ClaudeKeyRequest {
    pub api_key: String,
}

impl std::fmt::Debug for ClaudeKeyRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClaudeKeyRequest")
            .field("api_key", &"hidden")
            .finish()
    }
}
impl Drop for ClaudeKeyRequest {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.api_key);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SaveOptions {
    pub choices: Vec<SaveOption>,
    pub selected: u32,
    pub note: Option<String>,
    pub chosen: Option<String>,
    pub signed_in: bool,
    pub suggested_name: String,
    pub member_computer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SavedOnGithub {
    pub signed_in: bool,
    pub items: Vec<SavedAssistant>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SavedAssistant {
    pub owner: String,
    pub repo: String,
    pub slug: String,
    pub name: String,
    pub here: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct OpenSavedRequest {
    pub owner: String,
    pub repo: String,
    pub slug: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OpenedSaved {
    pub assistant: Assistant,
    pub backup: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TookNewest {
    pub assistant: Assistant,
    pub changed: u32,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SaveOption {
    pub kind: SaveKind,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SaveKind {
    Existing,
    Github,
    Local,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct SaveChoiceRequest {
    pub slug: String,
    pub choice: u32,
    pub kind: SaveKind,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct LinkRequest {
    pub link: Link,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Link {
    GithubSignup,
    GithubDevice,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SignInCode {
    pub user_code: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Said {
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClaudeCodeFolder {
    pub project: String,
    pub conversations: u32,
    pub read: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClaudeCodeFolders {
    pub found: bool,
    pub folders: Vec<ClaudeCodeFolder>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ReadRequest {
    pub slug: String,
    pub dry_run: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReadProgress {
    pub done: u32,
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReadCounts {
    pub questions: u32,
    pub held_out: u32,
    pub messages: u32,
    pub private_left_out: u32,
    pub unreadable: u32,
    pub first: Option<String>,
    pub last: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ChooseExportRequest {
    pub slug: String,
    pub folder: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExportStatus {
    pub name: String,
    pub ready: bool,
    pub chats: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Chat {
    pub uuid: String,
    pub title: String,
    pub created: String,
    pub messages: u32,
    pub mark: ChatMark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatList {
    pub chats: Vec<Chat>,
    pub mine: u32,
    pub not_mine: u32,
    pub unmarked: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct MarkChatsRequest {
    pub slug: String,
    pub mine: bool,
    pub uuids: Vec<String>,
    pub unmarked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClaudeaiCounts {
    pub chats: u32,
    pub messages: u32,
    pub private_left_out: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MergeCounts {
    pub questions: u32,
    pub held_out: u32,
    pub messages: u32,
    pub duplicates: u32,
    pub private_left_out: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChatMark {
    Mine,
    NotMine,
    Unmarked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClaudeCodeStatus {
    pub state: OnState,
    pub on_name: Option<String>,
    pub on_slug: Option<String>,
    pub out_of_date: bool,
    pub changed: bool,
    pub old_one: Option<OldOneFound>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OldOneFound {
    pub skill: bool,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct TurnOnRequest {
    pub slug: String,
    #[serde(default)]
    pub replace_old: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OnState {
    NotSetUp,
    Off,
    This,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct TurnOffRequest {
    pub slug: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClaudeAiFiles {
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ForgetPreview {
    pub files: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ForgetRequest {
    pub slug: String,
    pub files: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Spend {
    /// Set when Voice is signed in with a Claude subscription: today's calls and tokens, in words.
    /// The screens show it instead of the dollar estimate.
    pub usage: Option<String>,
    pub spent_usd: f64,
    /// 0 means no daily limit.
    pub daily_cap_usd: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SpendingLimit {
    /// 0 means no daily limit.
    pub daily_usd: f64,
    /// 0 means no limit for one step.
    pub call_usd: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct SpendingLimitRequest {
    pub slug: String,
    /// 0 means no daily limit.
    pub daily_usd: f64,
    /// 0 means no limit for one step.
    pub call_usd: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum ProviderKind {
    ClaudeCode,
    SelfHosted,
    Command,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProviderSetting {
    pub chosen: Option<ProviderKind>,
    pub in_use: Option<ProviderKind>,
    pub server: Option<ServerSummary>,
    pub command: Option<CommandSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServerSummary {
    pub address: String,
    pub model: String,
    pub network: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum CommandReach {
    OwnMachines,
    ThirdParty,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CommandSummary {
    pub program: String,
    pub model: String,
    pub reach: CommandReach,
    pub consented_on: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ProviderRequest {
    pub slug: String,
    pub provider: ProviderKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BuildProgress {
    pub line: String,
    pub spend: Spend,
    /// The build's steps done and in all; `None` for a refresh's test, which counts no steps.
    pub steps: Option<ReadProgress>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BuildDone {
    pub answered: u32,
    pub held_out: u32,
    pub tested: bool,
    pub spend: Spend,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InterviewOption {
    pub letter: String,
    pub label: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InterviewQuestion {
    pub n: u32,
    pub kind: String,
    pub question: String,
    pub multi_select: bool,
    pub recommended: Option<String>,
    pub options: Vec<InterviewOption>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct InterviewAnswer {
    pub n: u32,
    pub picks: Vec<String>,
    pub own_words: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InterviewStatus {
    pub thin_kinds: Vec<String>,
    pub answered: u32,
    pub thin_below: u32,
    pub questions: Vec<InterviewQuestion>,
    pub answers: Vec<InterviewAnswer>,
    pub kept: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DraftInterviewRequest {
    pub slug: String,
    pub replace: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct InterviewAnswersRequest {
    pub slug: String,
    pub answers: Vec<InterviewAnswer>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InterviewKept {
    pub kept: u32,
    pub unanswered: u32,
    pub private_left_out: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReportLevel {
    Strong,
    GettingThere,
    Thin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReportHelp {
    Interview,
    Claudeai,
    Time,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReportTest {
    pub right: u32,
    pub of: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReportArea {
    pub area: String,
    pub level: ReportLevel,
    pub examples: u32,
    pub help: Vec<ReportHelp>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BuildReport {
    pub built: String,
    pub overall: ReportLevel,
    pub answered: u32,
    pub thin_below: u32,
    pub held_out: u32,
    pub test: Option<ReportTest>,
    pub areas: Vec<ReportArea>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GrowthCounts {
    pub kept: u32,
    pub undone: u32,
    pub passing: u32,
    pub of: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReportView {
    pub report: Option<BuildReport>,
    pub unreadable: bool,
    pub growth: Option<GrowthCounts>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TestCounts {
    pub waiting: u32,
    pub in_use: u32,
    pub retired: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AreaTests {
    pub area: String,
    pub tests: TestCounts,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RefreshPoint {
    pub why: String,
    pub before: Vec<String>,
    pub after: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RefreshChange {
    pub id: String,
    pub drafted: String,
    pub summary: String,
    pub points: Vec<RefreshPoint>,
    pub learned_from: u32,
    pub approved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WaitingChangeView {
    /// The change waiting for the person's answer, shaped as Review shows it.
    pub change: Option<RefreshChange>,
    /// The file names a change that has been answered or no longer applies.
    pub closed: Option<WaitingClosed>,
    /// A plain sentence when the waiting file failed a check; nothing can be answered then.
    pub refused: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WaitingClosed {
    pub id: String,
    pub decision: WaitingDecision,
    /// True unless the answer that closed it was given in Voice's app.
    pub elsewhere: bool,
    /// What happens next to an approved change; None unless the decision is Approved.
    pub next: Option<ApprovedNext>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum ApprovedNext {
    /// This computer learns for the assistant each week, so Voice tests the change here.
    /// `saves`: a kept change is pushed with nobody watching (a GitHub save).
    /// `save_page`: a kept change waits for the person to save it from the Save page (an existing repo).
    TestsHere {
        saves: bool,
        #[serde(rename = "savePage")]
        save_page: bool,
    },
    /// Voice cannot test it here automatically, so the person tests it on Review.
    TestOnReview,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum WaitingDecision {
    Approved,
    Declined,
    Superseded,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct WaitingAnswerRequest {
    pub slug: String,
    pub id: String,
    pub approve: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReviewStatus {
    pub built: bool,
    pub areas: Vec<String>,
    pub tests: TestCounts,
    pub by_area: Vec<AreaTests>,
    pub change: Option<RefreshChange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct KeepAnswerRequest {
    pub slug: String,
    pub area: String,
    pub situation: String,
    pub wanted: String,
    pub assistant_said: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RefreshDrafted {
    pub change: Option<RefreshChange>,
    pub spend: Spend,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct RefreshAnswerRequest {
    pub slug: String,
    pub id: String,
    pub approve: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct RefreshApplyRequest {
    pub slug: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RefreshApplied {
    pub kept: bool,
    pub reason: String,
    pub spend: Spend,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ConvenePanelRequest {
    pub question: String,
    pub background: String,
    pub kind: String,
    pub seats: Vec<String>,
    pub time_box: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ResumePanelRequest {
    pub id: String,
    pub steer: Option<String>,
    pub time_box: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PanelIdRequest {
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PanelProgress {
    pub id: String,
    pub round: u32,
    pub line: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PanelRan {
    pub id: String,
    pub status: String,
    pub outcome: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PanelSummary {
    pub id: String,
    pub question: String,
    /// A panel from before Radio, which can only be read.
    pub read_only: bool,
    pub status: String,
    pub round: u32,
    pub outcome: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PanelDetail {
    pub summary: PanelSummary,
    pub kind: String,
    pub seats: Vec<String>,
    pub time_box: Option<String>,
    pub asked: bool,
    pub rounds: Vec<PanelRound>,
    /// What the person is told of their own posts that no brief held, over the whole panel.
    pub left_out: Option<String>,
    pub result: Option<PanelResultView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PanelRound {
    pub round: u32,
    pub d: f64,
    pub withheld: Vec<PanelWithheld>,
    pub failed: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PanelWithheld {
    pub seat: String,
    pub findings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PanelResultView {
    pub outcome: String,
    pub answer_text: Option<String>,
    pub answer_items: Vec<String>,
    pub groups: Vec<PanelGroup>,
    pub dissent: Vec<PanelDissent>,
    pub markdown: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PanelGroup {
    pub members: Vec<String>,
    pub weight: f64,
    pub answer_text: Option<String>,
    pub answer_items: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PanelDissent {
    pub seat: String,
    pub holdout: bool,
    pub objections: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct SkillsRequest {
    pub slug: String,
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillRow {
    pub id: String,
    pub name: String,
    pub place: String,
    pub state: SkillState,
    pub agreed_on: Option<String>,
    pub number: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Skills {
    pub skills: Vec<SkillRow>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillsWithdrawn {
    pub skills: Skills,
    pub mirror: MirrorAfter,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkillsRefreshed {
    pub lines: Vec<String>,
    pub copied: u32,
    pub agreed: u32,
    pub waiting: u32,
    pub new: u32,
    pub updated: u32,
    pub unchanged: u32,
    pub removed: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SkillState {
    Waiting,
    Agreed,
    Moved,
    NotOffered,
    NeverCopied,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MirrorAfter {
    NotThere,
    Removed,
    NotRemoved,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CalendarExport {
    pub name: String,
    pub folder: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CalendarEvent {
    pub title: String,
    pub place: Option<String>,
    pub start: String,
    pub end: String,
    pub all_day: bool,
    pub status: Option<EventStatus>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum EventStatus {
    Tentative,
    Confirmed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CalendarRead {
    pub events: Vec<CalendarEvent>,
    pub from: String,
    pub to: String,
    pub private_left_out: u32,
    pub not_understood: u32,
    pub more: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Permission {
    pub id: String,
    pub words: String,
    pub on: bool,
    pub given_on: Option<String>,
    pub past_days: u16,
    pub next_days: u16,
    pub window: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Permissions {
    pub permissions: Vec<Permission>,
    pub calendar: Option<CalendarExport>,
    pub calendar_problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PermissionsChanged {
    pub permissions: Permissions,
    pub said: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct GivePermissionRequest {
    pub slug: String,
    pub id: String,
    pub past_days: u16,
    pub next_days: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PermissionRequest {
    pub slug: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ChooseCalendarRequest {
    pub slug: String,
    pub folder: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct AuditRequest {
    pub slug: String,
    pub last: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AuditLog {
    pub lines: Vec<String>,
    pub unreadable: u32,
    pub older: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct AskRequest {
    pub slug: String,
    pub question: String,
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AskAnswer {
    pub answer: String,
    pub said: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BroughtIn {
    pub files: Vec<String>,
    pub assistant: Assistant,
    pub backup: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OldFile {
    pub name: String,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct BringInRequest {
    pub assistant: NewAssistantRequest,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LinkAddress {
    pub port: u16,
    pub addresses: Vec<String>,
    /// This computer's own name, the join form's first guess. Only the app's commands fill it.
    pub computer_name: Option<String>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Invite {
    pub code: String,
    pub expires_at: f64,
    pub port: u16,
    pub addresses: Vec<String>,
    pub recovery_file: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Joined {
    /// The fleet it joined; none when this computer was linked already.
    pub fleet: Option<String>,
    /// The name asked for.
    pub computer_name: String,
    /// Why that name isn't saved, in a sentence; none once it is.
    pub unnamed: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct RadioAddressRequest {
    pub address: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct RadioJoinRequest {
    pub slug: String,
    pub code: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct RadioNameRequest {
    pub name: String,
}

/// One request from Radio's own screen; `radio::screen` decides what may go through.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct RadioCallRequest {
    pub op: String,
    #[ts(type = "Record<string, unknown>")]
    pub request: serde_json::Map<String, serde_json::Value>,
}
/// Radio's own answer to its screen, passed on as it is.
pub type RadioAnswer = serde_json::Value;

impl std::fmt::Debug for Invite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Invite")
            .field("code", &"<hidden>")
            .field("expires_at", &self.expires_at)
            .field("port", &self.port)
            .field("addresses", &self.addresses)
            .field("recovery_file", &self.recovery_file)
            .finish()
    }
}

impl std::fmt::Debug for RadioJoinRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RadioJoinRequest")
            .field("code", &"<hidden>")
            .field("slug", &self.slug)
            .field("name", &self.name)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Sent {
    pub to: String,
    pub at: f64,
    #[ts(type = "number")]
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SentFrom {
    pub name: String,
    pub at: f64,
    #[ts(type = "number")]
    pub records: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Taken {
    pub taken: u32,
    pub refused: u32,
    pub computers: Vec<SentFrom>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HistoryStatus {
    pub pending: bool,
    pub last_sent: Option<Sent>,
    pub computers: Vec<SentFrom>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PracticeRoundView {
    pub round: Option<PracticeRound>,
    pub refused: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PracticeRound {
    pub id: String,
    pub drafted: String,
    pub questions: Vec<PracticeQuestion>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PracticeQuestion {
    pub n: u8,
    pub kind: String,
    pub question: String,
    pub options: Vec<PracticeOption>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PracticeOption {
    pub letter: String,
    pub label: String,
    pub description: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PracticeAnswerRequest {
    pub slug: String,
    pub round: String,
    pub picks: Vec<PracticePick>,
    pub words: Vec<PracticeWords>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PracticePick {
    pub n: u8,
    pub letter: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PracticeWords {
    pub n: u8,
    pub text: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PracticeAnswered {
    pub kept: u32,
    pub refused: u32,
    pub unanswered: u32,
    pub line: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RunningFlight {
    pub room: String,
    #[ts(type = "number")]
    pub seq: u64,
    pub flight: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FlightsStatus {
    pub running: Option<RunningFlight>,
    pub waiting: u32,
    pub held: u32,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FlightRun {
    pub room: String,
    #[ts(type = "number")]
    pub seq: u64,
    pub flight: String,
    #[ts(type = "number")]
    pub started: u64,
    #[ts(type = "number | null")]
    pub ended: Option<u64>,
    pub status: String,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HeldSummary {
    pub room: String,
    #[ts(type = "number")]
    pub seq: u64,
    pub flight: String,
    pub action: String,
    pub repo: String,
    #[ts(type = "number")]
    pub pr: u64,
    #[ts(type = "number")]
    pub held_at: u64,
    #[ts(type = "number")]
    pub expires_at: u64,
    pub head_moved: bool,
    pub summary: String,
    pub comments: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FlightLineComment {
    pub path: String,
    #[ts(type = "number")]
    pub line: u64,
    pub side: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HeldDetail {
    pub summary: HeldSummary,
    pub body: Option<String>,
    pub line_comments: Vec<FlightLineComment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct HeldRequest {
    pub room: String,
    #[ts(type = "number")]
    pub seq: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Approved {
    pub outcome: ApprovalOutcome,
    pub link: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Declined {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ApprovalOutcome {
    Posted,
    Expired,
    Closed,
    HeadMoved,
}
