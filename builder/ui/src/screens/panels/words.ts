// Rust's own sentences, held to them by a test in `api/tests/panels.rs`.
export const RADIO_NEEDED = "Panels need Radio, and Radio isn't running on this computer."
/** What a panel call answers when Radio isn't running. */
export const RADIO_DOWN = "Panels need Radio, and Radio isn't running on this computer. To start it, run voice radio install in a terminal."
export const OLD_PANEL = "This panel is from an older Voice, so it can only be read. To ask again, start a new panel."

export function statusWords(status: string, round: number, readOnly = false): string {
  const after = round === 0 ? 'before the first round' : `after round ${round}`
  if (readOnly) {
    switch (status) {
      case 'running':
      case 'paused':
      case 'stopped': return `Stopped ${after}.`
      case 'failed': return `It stopped on a problem ${after}.`
    }
  }
  switch (status) {
    case 'running': return `Running: ${round === 0 ? 'before the first round' : `round ${round}`}.`
    case 'paused': return 'Waiting for you: how long may they take?'
    case 'stopped': return `Stopped ${after}. You can carry on from here.`
    case 'failed': return `It stopped on a problem ${after}. You can try again from there.`
    case 'closed': return `Finished ${after}.`
    default: return "This panel's state couldn't be read."
  }
}
export function outcomeWords(outcome: string): string {
  switch (outcome) {
    case 'agreed': return 'They agreed.'
    case 'deadlock': return "They couldn't agree."
    case 'open':
    case 'time_box': return 'Time ran out before they agreed.'
    case 'round_limit': return 'They used all their rounds before they agreed.'
    default: return "This result's outcome couldn't be read."
  }
}
export function findingWords(finding: string): string {
  switch (finding) {
    case 'email': return 'an email address'
    case 'path': return 'a file or folder location'
    case 'term': return 'a private word'
    case 'private': return 'something personal'
    case 'secret': return 'something that looks like a password or key'
    default: return 'something private'
  }
}
export const TIME_LIMITS: { value: string | null; label: string }[] = [
  { value: null, label: 'Ask me after five minutes' },
  { value: '15m', label: '15 minutes' },
  { value: '1h', label: 'An hour' },
  { value: 'deadlock', label: 'No limit: until they agree or get stuck' },
]
