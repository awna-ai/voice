import { expect, it } from 'vitest'
import { assistant, screen } from '../../test-support'
import RoleList from './RoleList.vue'

const pebble = { ...assistant, name: 'Pebble' }
const roles = [
  { id: 'designer', label: 'Designer', kinds: ['scope', 'framing'], skills: ['design-guide'], taste: null },
  { id: 'builder', label: 'Builder', kinds: ['tooling'], skills: [], taste: null },
]
it('lists role labels, counts and shared skills with an active item', async () => {
  const wrapper = screen(RoleList, undefined, { assistant: pebble, roles, shared: [{ skill: 'planning', reason: 'Every role plans.' }], active: 'designer' })
  expect(wrapper.attributes('aria-label')).toBe("Pebble's roles")
  const items = wrapper.findAll('.list-group-item')
  expect(items.map(item => item.get('.fw-bold').text())).toEqual(['Designer', 'Builder', 'Shared skills'])
  expect(items[0]!.text()).toContain('2 kinds · 1 skill')
  expect(items[2]!.text()).toContain('1 skill with no role')
  expect(items[0]!.classes()).toContain('active')
  expect(items[0]!.attributes('aria-current')).toBe('true')
  expect(items[1]!.attributes('aria-current')).toBeUndefined()
  await items[1]!.trigger('click')
  await items[2]!.trigger('click')
  expect(wrapper.emitted('select')).toEqual([['builder'], ['shared']])
})

it('counts multiple skills with no role', () => {
  const shared = Array.from({ length: 12 }, (_, i) => ({ skill: `skill-${i}`, reason: 'Loads with a project.' }))
  const wrapper = screen(RoleList, undefined, { assistant: pebble, roles, shared, active: 'shared' })
  expect(wrapper.findAll('.list-group-item')[2]!.text()).toContain('12 skills with no role')
})
