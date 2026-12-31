import assert from 'node:assert/strict'
import { test } from 'node:test'
import { phoenixShadowSwitch } from '../src/phoenix-shadows.ts'

const launch = { engine: 'native', rdna2ShadowFix: true, phoenixShadows: false }
const render = (changes = {}, vendor = 'amd', shortcut = false, rtOff = true) =>
  phoenixShadowSwitch({ ...launch, ...changes }, vendor, shortcut, rtOff)
const input = html => html.match(/<input[^>]+>/)[0]

test('the regular launcher exposes the opt-in, including with ray tracing off', () => {
  const html = render()
  assert.match(input(html), /data-option="phoenixShadows"/)
  assert.doesNotMatch(input(html), / checked| disabled/)
  assert.match(html, /Ray tracing remains off/)
  assert.match(input(render({ phoenixShadows: true })), / checked/)
  assert.doesNotMatch(render({}, 'amd', false, false), /remains off/)
})

test('Classic and unsupported RT configurations explain the restriction', () => {
  for (const html of [render({engine:'classic'}), render({}, 'intel', false, false), render({}, 'nvidia', false, false), render({rdna2ShadowFix:false}, 'amd', false, false)]) {
    assert.match(input(html), /data-locked="true" disabled/)
  }
  assert.match(render({rdna2ShadowFix:false}, 'amd', false, false), /AMD RT shadow fix/)
  assert.match(render({engine:'classic'}), /Native PC renderer/)
})

test('the legacy shortcut is shown as a session override, separate from the saved preference', () => {
  const html = render({}, 'amd', true)
  assert.match(input(html), / checked disabled/)
  assert.match(html, /this session/)
  assert.doesNotMatch(input(render()), / checked/)
})

test('shadow maps are independent of the RT master and the Phoenix RT adapter check', () => {
  for (const vendor of ['amd', 'intel', 'nvidia', 'other']) {
    const html = render({rdna2ShadowFix:false, phoenixShadows:true}, vendor)
    assert.match(input(html), / checked/)
    assert.doesNotMatch(input(html), / disabled/)
    assert.match(html, /nearby sun and lamp shadows/)
  }
  assert.match(render({sharpShadows:true}), /takes priority/)
  assert.match(render({}, 'amd', false, false), /Phoenix RT fixes/)
})
