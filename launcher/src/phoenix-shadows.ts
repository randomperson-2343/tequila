// For RT the renderer checks the actual adapter. Do not guess its PCI ID from the display name.
export function phoenixShadowSwitch(
  launch: { engine: string; rdna2ShadowFix: boolean; phoenixShadows: boolean; sharpShadows?: boolean },
  vendor: string | undefined,
  shortcut: boolean,
  rayTracingOff: boolean,
) {
  const reason = launch.engine !== 'native' ? 'Select the Native PC renderer first.'
    : !rayTracingOff && (vendor === 'nvidia' || vendor === 'intel') ? 'RT fixes require AMD Phoenix graphics.'
    : !rayTracingOff && !launch.rdna2ShadowFix ? 'Enable AMD RT shadow fix in Advanced settings first.'
    : shortcut ? 'Enabled for this session. Reopen the regular launcher to change it.'
    : ''
  const checked = shortcut || launch.phoenixShadows
  const hint = reason || (rayTracingOff
    ? launch.sharpShadows ? 'Sharp Sun & Night Shadows takes priority. Ray tracing remains off.'
      : 'Prioritizes nearby sun and lamp shadows next launch. Ray tracing remains off.'
    : 'AMD Phoenix RT fixes apply next launch.')
  return `<div class="quick-item">
    <div class="quick-copy">
      <label class="quick-label" for="quick-phoenix-shadows">Experimental RDNA 3 shadows</label>
      <small class="quick-hint" id="phoenix-shadow-hint">${hint}</small>
    </div>
    <div class="quick-pair">
      <label class="switch">
        <input id="quick-phoenix-shadows" type="checkbox" role="switch" data-option="phoenixShadows"
          aria-describedby="phoenix-shadow-hint" data-locked="${!!reason}"${checked ? ' checked' : ''}${reason ? ' disabled' : ''}>
        <span class="switch-track"></span>
      </label>
      <small class="quick-hint">${checked ? 'On' : 'Off'}</small>
    </div>
  </div>`
}
