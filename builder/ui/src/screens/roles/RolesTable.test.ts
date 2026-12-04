import { expect, it } from 'vitest'
import { assistant, button, fakeBackend, screen } from '../../test-support'
import RolesTable from './RolesTable.vue'

const pebble = { ...assistant, name: 'Pebble' }
const roles = [
  { id: 'designer', label: 'Designer', kinds: ['scope'], skills: ['design-guide'], taste: { file: 'facets/designer.md', bytes: 8089, changedOn: '2026-12-04' } },
  { id: 'builder', label: 'Builder', kinds: ['tooling'], skills: [], taste: null },
]

it('shows the approved table with qualified names and taste metadata without reading notes', () => {
  const backend = fakeBackend()
  const wrapper = screen(RolesTable, backend, { assistant: pebble, roles })
  expect(wrapper.findAll('th').map(item => item.text())).toEqual(['Role', 'Kinds of decision', 'Skills', 'Taste notes'])
  expect(wrapper.findAll('tbody tr').map(item => item.findAll('td')[0]!.text())).toEqual(['Pebble · Designer', 'Pebble · Builder'])
  expect(wrapper.get('table').classes()).toEqual(expect.arrayContaining(['table-sm', 'table-vcenter', 'card-table', 'mb-0']))
  expect(wrapper.text()).toContain('scope')
  expect(wrapper.text()).toContain('design-guide')
  expect(wrapper.text()).toContain('None yet')
  expect(wrapper.text()).toContain('None')
  expect(wrapper.get('code').text()).toBe('facets/designer.md')
  expect(wrapper.text()).toContain('7.9 KB, changed 4 December')
  expect(backend.readTaste).not.toHaveBeenCalled()
  expect(wrapper.findAll('button')).toHaveLength(0)
})
it('offers an optional Change column and names the selected role in its event', async () => {
  const wrapper = screen(RolesTable, undefined, { assistant: pebble, roles, change: true })
  expect(wrapper.findAll('th').at(-1)!.text()).toBe('Change')
  await button(wrapper, 'Change').trigger('click')
  expect(wrapper.emitted('change')).toEqual([['designer']])
})
