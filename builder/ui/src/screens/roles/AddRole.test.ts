import { DOMWrapper, flushPromises } from '@vue/test-utils'
import { expect, it } from 'vitest'
import { assistant, screen } from '../../test-support'
import AddRole from './AddRole.vue'
import { roleMap } from './test-data'

it('labels a newly discovered skill without claiming it moved from shared skills', async () => {
  const map = roleMap()
  screen(AddRole, undefined, { assistant, roles: map.roles, shared: map.shared, skills: map.skillsOnComputer, disabled: false })
  const dialog = new DOMWrapper(document.body).get('[role="dialog"]')
  await dialog.get('#new-skill').setValue('release')
  await dialog.get('[aria-label="release-notes"]').trigger('click')
  const row = dialog.findAll('.border-bottom').find(item => item.text().includes('release-notes'))!
  expect(row.text()).toContain('new on this computer')
  expect(row.text()).not.toContain('moves here from shared skills')
})

it('keeps a save refusal visible inside the dialog', () => {
  const map = roleMap()
  screen(AddRole, undefined, { assistant, roles: map.roles, shared: map.shared, skills: map.skillsOnComputer, disabled: false, error: 'These roles changed. Look again.' })
  const dialog = new DOMWrapper(document.body).get('[role="dialog"]')
  expect(dialog.get('.alert-danger').text()).toBe('These roles changed. Look again.')
})

it('removes an already selected owned skill from later searches', async () => {
  const map = roleMap()
  screen(AddRole, undefined, { assistant, roles: map.roles, shared: map.shared, skills: map.skillsOnComputer, disabled: false })
  const dialog = new DOMWrapper(document.body).get('[role="dialog"]')
  await dialog.get('[aria-label="Add a skill"]').setValue('research')
  await dialog.get('[aria-label="research-methods"]').trigger('click')
  await dialog.get('[aria-label="Add a skill"]').setValue('research')
  expect(dialog.find('[aria-label="research-methods"]').exists()).toBe(false)
})

it('focuses and traps the dialog, makes the background inert and restores prior state without inline styles', async () => {
  const page = document.createElement('div'); page.className = 'page'
  const opener = document.createElement('button'); page.append(opener); document.body.append(page); opener.focus()
  const overflow = document.body.style.overflow
  const map = roleMap()
  const wrapper = screen(AddRole, undefined, { assistant, roles: map.roles, shared: map.shared, skills: map.skillsOnComputer, disabled: false })
  await flushPromises()
  const dialog = new DOMWrapper(document.body).get('[role="dialog"]')
  expect(page.inert).toBe(true)
  expect(document.body.classList.contains('modal-open')).toBe(true)
  expect(document.body.style.overflow).toBe(overflow)
  const input = dialog.get<HTMLInputElement>('#new-role')
  expect(document.activeElement).toBe(input.element)
  await input.setValue('Writer')
  const last = dialog.findAll('button').at(-1)!
  last.element.focus()
  await dialog.trigger('keydown', { key: 'Tab' })
  expect(document.activeElement).toBe(dialog.get('button').element)
  await dialog.trigger('keydown', { key: 'Escape' })
  expect(wrapper.emitted('cancel')).toEqual([[]])
  wrapper.unmount()
  expect(page.inert).toBe(false)
  expect(document.activeElement).toBe(opener)
  expect(document.body.classList.contains('modal-open')).toBe(false)
  page.remove()
})
