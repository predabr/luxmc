(() => {
  const owner = document.body?.dataset?.commerce === 'owner';
  const keys = new Set(['f12']);
  const combinations = new Set(['i', 'j', 'c', 'k', 'u', 's', 'p']);

  document.addEventListener('keydown', event => {
    const key = String(event.key || '').toLowerCase();
    const modified = event.ctrlKey || event.metaKey;
    if (keys.has(key) || (modified && event.shiftKey && combinations.has(key)) || (modified && ['u', 's', 'p'].includes(key))) {
      event.preventDefault();
      event.stopImmediatePropagation();
    }
  }, { capture: true });

  document.addEventListener('contextmenu', event => event.preventDefault(), { capture: true });
  document.addEventListener('dragstart', event => event.preventDefault(), { capture: true });

  if (!owner) return;

  document.addEventListener('selectstart', event => event.preventDefault(), { capture: true });
  document.addEventListener('copy', event => event.preventDefault(), { capture: true });
  document.addEventListener('cut', event => event.preventDefault(), { capture: true });
  document.addEventListener('paste', event => {
    const target = event.target;
    if (target instanceof HTMLInputElement && (target.type === 'password' || target.autocomplete === 'one-time-code')) return;
    event.preventDefault();
  }, { capture: true });
  document.addEventListener('beforeprint', event => event.preventDefault(), { capture: true });

  let tripped = false;
  const closeTools = () => {
    if (tripped || document.readyState !== 'complete') return;
    const widthGap = (window.outerWidth || 0) - (window.innerWidth || 0);
    const heightGap = (window.outerHeight || 0) - (window.innerHeight || 0);
    if (widthGap < 180 && heightGap < 180) return;
    tripped = true;
    document.body.replaceChildren();
    const notice = document.createElement('p');
    notice.textContent = 'Acesso encerrado: ferramentas de desenvolvedor detectadas.';
    document.body.append(notice);
    window.location.replace('/');
  };
  window.setInterval(closeTools, 1200);
  closeTools();
})();
