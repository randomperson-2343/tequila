import assert from 'node:assert/strict'
import test from 'node:test'
import { handheldRow } from '../src/handheld.ts'
const debugVars = '# Tequila handheld 1.1 - begin\r\nLARP_PC_FILE_FINER_MIB=24\r\n# Tequila handheld 1.1 - end'
const launch = {engine:'native', console:'series-s', resolution:'1600x900', frameCap:'60', debugVars}
const values = {ray_tracing:'off',upscaler:'fsr',upscaler_mode:'quality',frame_generation:'off'}
const view = (opts = {}, undo = false, disabled = false, settings = {}) =>
  handheldRow({...launch,...opts}, k => ({...values,...settings})[k], undo, disabled)
const active = s => s.match(/data-action="handheld-(\w+)"[^>]+aria-pressed="true"/)?.[1]
test('Play offers both profiles immediately and keeps undo conditional', () => {
  const html = view({debugVars:''})
  assert.match(html, /handheld-standard/)
  assert.match(html, /handheld-shadows/)
  assert.doesNotMatch(html, /handheld-undo/)
  assert.equal(active(html),undefined)
  assert.equal((view({},true,true).match(/ disabled>/g) || []).length,3)
})
test('existing profiles from the helper are recognized without applying them', () => {
  assert.equal(active(view()),'standard')
  assert.equal(active(view({debugVars:debugVars.replace('=24','=24\nLARP_CSM_LAMBDA=0.92')})),'shadows')
  assert.equal(active(view({engine:'classic'})),undefined)
  assert.equal(active(view({},true,false,{ray_tracing:'hardware'})),undefined)
  assert.doesNotMatch(view({debugVars:'<script>test</script>'}), /<script>/)
})
