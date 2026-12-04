import { expect, it } from 'vitest'
import { screen } from '../../test-support'
import Badge from './Badge.vue'

it.each([['new', 'New'], ['changed', 'Changed']] as const)('shows the %s badge', (kind, text) => {
  const wrapper = screen(Badge, undefined, { kind })
  expect(wrapper.text()).toBe(text)
  expect(wrapper.classes()).toEqual(expect.arrayContaining(['badge', 'bg-azure-lt', 'ms-1']))
})
