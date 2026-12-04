// Hinge input controls a visual effect only; responsive width controls layout.
function foldVisuals(state) {
  const available = state?.available === true && Number.isFinite(state.angle);
  const angle = available ? Math.max(0, Math.min(180, state.angle)) : 180;
  // iOS supplies an authoritative posture: its cover display can retain an
  // intermediate angle while the hinge reports closed. Android supplies angles.
  const partial = available && (typeof state.partial === 'boolean'
    ? state.partial : angle > 0.5 && angle < 179.5);
  return { available, angle, partial, blur: partial ? Math.round((1 - angle / 180) * 1800) / 100 : 0 };
}
if (typeof module !== 'undefined') module.exports = {foldVisuals};
if (typeof window !== 'undefined' && typeof document !== 'undefined') (() => {
  window.mediaManagerFoldCleanup?.();
  let frame = 0, latest = window.mediaManagerFoldState;
  const apply = () => {
    frame = 0;
    const state = foldVisuals(latest);
    const root = document.documentElement;
    root.dataset.foldable = String(state.available);
    root.dataset.foldPartial = String(state.partial);
    root.style.setProperty('--fold-blur', `${state.blur}px`);
  };
  const update = event => {
    latest = event.detail;
    if (!frame) frame = requestAnimationFrame(apply);
  };
  window.addEventListener('media-manager-fold', update);
  window.mediaManagerFoldCleanup = () => {
    cancelAnimationFrame(frame);
    window.removeEventListener('media-manager-fold', update);
    delete document.documentElement.dataset.foldable;
    delete document.documentElement.dataset.foldPartial;
    document.documentElement.style.removeProperty('--fold-blur');
    delete window.mediaManagerFoldCleanup;
  };
  apply();
  // Request a snapshot after navigation: the initial native event may have
  // arrived before this document and its listeners existed.
  const bridge = window.MediaManagerStorage || window.webkit?.messageHandlers?.MediaManagerStorage;
  try { bridge?.postMessage(JSON.stringify({op:'foldState'})); } catch (_) { /* Optional hardware bridge. */ }
})();
