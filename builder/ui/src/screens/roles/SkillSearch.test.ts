import { expect, it } from 'vitest'
import { screen } from '../../test-support'
import SkillSearch from './SkillSearch.vue'
import { roleMap } from './test-data'

it('excludes selected skills even when they are still in another role or shared', async () => {
  const map = roleMap()
  const wrapper = screen(SkillSearch, undefined, { label: 'Add a skill', roles: map.roles, shared: map.shared, skills: map.skillsOnComputer, exclude: ['research-methods', 'planning'] })
  await wrapper.get('input').setValue('research')
  expect(wrapper.find('[aria-label="research-methods"]').exists()).toBe(false)
  await wrapper.get('input').setValue('planning')
  expect(wrapper.find('[aria-label="planning"]').exists()).toBe(false)
})

it('searches owned, shared and discovered skills with their locations and emits one selection', async () => {
  const map = roleMap()
  const wrapper = screen(SkillSearch, undefined, { label: 'Add a skill', roles: map.roles, shared: map.shared, skills: map.skillsOnComputer, current: 'designer' })
  await wrapper.get('input').setValue('research')
  expect(wrapper.text()).toContain('now in Research · moves here')
  await wrapper.get('[aria-label="research-methods"]').trigger('click')
  expect(wrapper.emitted('select')).toEqual([['research-methods']])
  await wrapper.get('input').setValue('planning')
  expect(wrapper.text()).toContain('shared · moves here')
  await wrapper.get('input').setValue('release')
  expect(wrapper.text()).toContain('new on this computer')
  await wrapper.setProps({ disabled: true })
  expect(wrapper.get('button').attributes('disabled')).toBeDefined()
})
