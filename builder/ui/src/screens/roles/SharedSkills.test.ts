import { expect, it } from 'vitest'
import { assistant, button, screen } from '../../test-support'
import SharedSkills from './SharedSkills.vue'
import { roleMap } from './test-data'

it('shows unowned skills and reasons, and assigns a skill to a chosen role', async () => {
  const map = roleMap()
  const wrapper = screen(SharedSkills, undefined, { assistant, roles: map.roles, shared: map.shared, skills: map.skillsOnComputer, disabled: false })
  expect(wrapper.get('p.text-secondary').text()).toBe('No role owns these skills, so none of their taste collects in one role. Each one says why: some load with a project, some every role uses, some belong to another assistant.')
  expect(wrapper.text()).toContain('New on this computer')
  expect(wrapper.find('[aria-label="Why planning is shared"]').exists()).toBe(false)
  expect(wrapper.text()).toContain('Every role plans.')
  await wrapper.get('[aria-label="Why release-notes is shared"]').setValue('Used everywhere.')
  expect(wrapper.emitted('reason')).toEqual([['release-notes', 'Used everywhere.']])
  await button(wrapper, 'Give it a role…').trigger('click')
  await wrapper.get('[aria-label="Role for planning"]').setValue('designer')
  expect(wrapper.emitted('move')).toEqual([['planning', 'designer']])
  await button(wrapper, 'Save shared skills').trigger('click')
  expect(wrapper.emitted('save')).toEqual([[]])
})
