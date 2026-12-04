import { flushPromises } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { assistant, fakeBackend, screen } from '../test-support'
import { roleMap } from './roles/test-data'
import Roles from './Roles.vue'

it('loads the assistant roles and shows the manage editor', async () => {
  const backend = fakeBackend({ roles: vi.fn().mockResolvedValue(roleMap()) })
  const wrapper = screen(Roles, backend, { assistant }); await flushPromises()
  expect(backend.roles).toHaveBeenCalledExactlyOnceWith({ slug: assistant.slug })
  expect(wrapper.get('h2').text()).toContain(`${assistant.name}'s roles`)
  expect(wrapper.text()).toContain(`${assistant.name} · Designer`)
})
it('suggests roles when the assistant has no map', async () => {
  const backend = fakeBackend({ suggestRoles: vi.fn().mockResolvedValue(roleMap()) })
  const wrapper = screen(Roles, backend, { assistant }); await flushPromises()
  expect(backend.suggestRoles).toHaveBeenCalledWith({ slug: assistant.slug })
  expect(wrapper.text()).toContain('Use these roles')
})
it('shows a plain load refusal', async () => {
  const wrapper = screen(Roles, fakeBackend({ roles: vi.fn().mockRejectedValue({ message: 'The roles file needs attention.' }) }), { assistant }); await flushPromises()
  expect(wrapper.get('.alert-danger').text()).toBe('The roles file needs attention.')
})
