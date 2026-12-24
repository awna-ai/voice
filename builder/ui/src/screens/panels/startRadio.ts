import type { Backend } from '../../backend'

const starts = new WeakMap<Backend, Promise<void>>()

export function radioIsStarting(backend: Backend): boolean {
  return starts.has(backend)
}
/** Starts Radio once: a panel screen opened while it starts waits for that start, not for one of its own. */
export function startRadio(backend: Backend): Promise<void> {
  const going = starts.get(backend)
  if (going) return going
  const start = backend.radioStart().finally(() => starts.delete(backend))
  starts.set(backend, start)
  return start
}
