// The renderer checks the actual adapter. Do not guess its PCI ID from the display name.
export function phoenixShadowSwitch(
  launch: { engine: string; rdna2ShadowFix: boolean; phoenixShadows: boolean },
  vendor: string | undefined,
  shortcut: boolean,
  rayTracingOff: boolean,
) {
  const reason = launch.engine !== 'native' ? 'Select the Native PC renderer first.'
    : vendor === 'nvidia' || vendor === 'intel' ? 'Only supported on AMD Phoenix graphics.'
    : !launch.rdna2ShadowFix ? 'Enable AMD RT shadow fix in Advanced settings first.'
    : shortcut ? 'Enabled for this session. Reopen the regular launcher to change it.'
    : ''
  const checked = shortcut || launch.phoenixShadows
  const hint = reason || ('AMD Phoenix only. Applies next launch.' +
    (rayTracingOff ? ' Ray tracing remains off.' : ''))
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
