import type { Roles } from '../../types/generated/Roles'

export function roleMap(): Roles {
  return {
    hasMap: true, version: 'loaded-version', skillsDir: '~/.claude/skills', editable: true, notEditable: null,
    kinds: ['layout', 'scope'], skillsOnComputer: ['design-guide', 'research-methods', 'planning', 'release-notes'],
    roles: [
      { id: 'designer', label: 'Designer', kinds: ['layout'], skills: ['design-guide'], taste: { file: 'facets/designer.md', bytes: 8089, changedOn: '2026-12-04' } },
      { id: 'research', label: 'Research', kinds: ['scope'], skills: ['research-methods'], taste: null },
    ],
    shared: [{ skill: 'planning', reason: 'Every role plans.' }],
    check: { passed: true, problems: [], kinds: 2, skills: 2, shared: 1, skillsFolder: 'checked' },
  }
}
