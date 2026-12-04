import { expect, it } from 'vitest'
import { assistant, button, screen } from '../../test-support'
import RemoveRole from './RemoveRole.vue'
import { roleMap } from './test-data'

it('names the role, keeps taste files and chooses where its kinds and skills move', async () => {
  const map = roleMap()
  const wrapper = screen(RemoveRole, undefined, { assistant, role: map.roles[0], roles: map.roles, disabled: false })
  expect(wrapper.get('h3').text()).toBe('Remove Example · Designer?')
  expect(wrapper.text()).toContain('The taste notes file stays in the folder.')
  expect(wrapper.text()).toContain('design-guide')
  await wrapper.get('select').setValue('research')
  await button(wrapper, 'Remove Designer').trigger('click')
  expect(wrapper.emitted('remove')).toEqual([['research']])
  await button(wrapper, 'Cancel').trigger('click')
  expect(wrapper.emitted('cancel')).toEqual([[]])
})
