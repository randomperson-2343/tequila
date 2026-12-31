export type HandheldMode = 'standard' | 'shadows' | 'undo'

// Only fixed labels enter the markup. Detect the standalone helper as well.
export function handheldRow(
  launch: { debugVars: string; engine: string; resolution: string; console: string; frameCap: string },
  setting: (key: string) => string,
  undo: boolean,
  disabled: boolean,
): string {
  const block = (launch.debugVars ?? '').split('# Tequila handheld 1.1 - begin')[1]?.split('# Tequila handheld 1.1 - end')[0]
  const matches = block !== undefined && launch.engine === 'native' && launch.console === 'series-s'
    && launch.resolution === '1600x900' && launch.frameCap === '60'
    && setting('upscaler') === 'fsr' && setting('upscaler_mode') === 'quality'
    && setting('ray_tracing') === 'off' && setting('frame_generation') === 'off'
  const withShadows = block?.includes('LARP_LOCAL_TIER_BOOST=1.25') || block?.includes('LARP_CSM_LAMBDA=0.92')
  const selected = matches ? (withShadows ? 'shadows' : 'standard') : undefined
  const button = (mode: HandheldMode, text: string, description: string) => {
    const active = mode === selected
    return `<button type="button" data-action="handheld-${mode}" class="btn sm${active ? ' primary' : ''}"
      title="${description}"${mode === 'undo' ? '' : ` aria-pressed="${active}"`}${disabled ? ' disabled' : ''}>${text}</button>`
  }
  return `<div class="quick-item handheld-profiles" role="group" aria-label="Handheld profiles">
    <div class="quick-copy">
      <span class="quick-label">Handheld</span>
      <small class="quick-hint">900p · FSR Quality · 60 FPS cap · Ray tracing off</small>
      <small class="quick-hint">Enhanced shadows favor nearby sunlight and lamps. Experimental.</small>
    </div>
    <div class="quick-pair">
      ${button('standard', 'Standard', 'Apply Native with Series S textures and lighter streaming')}
      ${button('shadows', 'Enhanced shadows', 'Apply the handheld profile with experimental shadow maps')}
      ${undo ? button('undo', 'Undo', 'Restore settings from before the first handheld selection') : ''}
    </div>
  </div>`
}
