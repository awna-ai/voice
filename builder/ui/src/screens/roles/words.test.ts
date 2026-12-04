import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import * as roleWords from './words'
import { expect, it } from 'vitest'
import { assistant, source } from '../../test-support'
import type { Role } from '../../types/generated/Role'
import type { RolesProblem } from '../../types/generated/RolesProblem'
import { checkPassed, count, problemSentence, roleName, tasteSize } from './words'

const pebble = { ...assistant, name: 'Pebble' }
const roles: Role[] = [
  { id: 'designer', label: 'Designer', kinds: ['scope'], skills: ['design-guide'], taste: null },
  { id: 'builder', label: 'Builder', kinds: ['tooling'], skills: ['frontend'], taste: null },
]

it.each([[0, '0 skills'], [1, '1 skill'], [2, '2 skills']])('counts %i skills', (n, text) => {
  expect(count(Number(n), 'skill')).toBe(text)
})
it('supports an irregular plural and qualifies a role with its assistant', () => {
  expect(count(2, 'skill is', 'skills are')).toBe('2 skills are')
  expect(roleName(pebble, roles[0]!)).toBe('Pebble · Designer')
})
it('formats taste size with one decimal and a day and month', () => {
  expect(tasteSize({ file: 'facets/designer.md', bytes: 8089, changedOn: '2026-12-04' })).toBe('7.9 KB, changed 4 December')
})
it('gives the exact check line, including shared skills only when present', () => {
  const check = { passed: true, problems: [], kinds: 2, skills: 2, shared: 1, skillsFolder: 'checked' as const }
  expect(checkPassed(pebble, check)).toBe("Each of Pebble's 2 kinds of decision and 2 skills has exactly one role. 1 skill belongs to no role, with a reason.")
  expect(checkPassed(pebble, { ...check, shared: 12 })).toBe("Each of Pebble's 2 kinds of decision and 2 skills has exactly one role. 12 skills belong to no role, each with a reason.")
  expect(checkPassed(pebble, { ...check, shared: 0 })).toBe("Each of Pebble's 2 kinds of decision and 2 skills has exactly one role.")
})
it.each<[RolesProblem, string]>([
  [{ kind: 'unownedCategory', category: 'scope' }, 'scope has no role.'],
  [{ kind: 'categoryOwnedTwice', category: 'scope', ids: ['designer', 'builder'] }, 'scope is in Designer and Builder.'],
  [{ kind: 'unknownCategory', id: 'designer', category: 'unknown' }, 'unknown in Designer is not a kind of decision.'],
  [{ kind: 'skillOwnedTwice', skill: 'design-guide', ids: ['designer', 'builder'] }, 'design-guide is in Designer and Builder.'],
  [{ kind: 'skillOwnedAndShared', skill: 'design-guide', ids: ['designer'] }, 'design-guide is in Designer and is also shared.'],
  [{ kind: 'listedTwice', id: 'designer', field: 'skills', value: 'design-guide' }, 'design-guide is listed twice in Designer.'],
  [{ kind: 'unownedSkill', skill: 'release-notes' }, 'release-notes has no role.'],
  [{ kind: 'noSkillsFolder', name: 'Pebble', path: '~/skills' }, "The skills folder Pebble's roles name is missing. Make that folder again, or ask whoever set it up, then save."],
])('explains $kind as a plain sentence', (problem, text) => {
  expect(problemSentence(problem, roles)).toBe(text)
})

it('pins the stale-taste refusal tail to the Rust save sentence', () => {
  expect(roleWords.tasteChangedTail).toBe('taste notes changed since you opened them. Open them again, then save.')
  const rust = readFileSync(join(source, '../../api/src/roles.rs'), 'utf8')
  expect(rust).toContain(`"{label}'s ${roleWords.tasteChangedTail}"`)
})
