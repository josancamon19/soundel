for (const button of document.querySelectorAll('[data-dialog]')) {
  button.addEventListener('click', () => document.getElementById(button.dataset.dialog).showModal());
}
for (const dialog of document.querySelectorAll('dialog')) {
  dialog.addEventListener('click', event => {
    if (event.target !== dialog) return;
    const box = dialog.getBoundingClientRect();
    if (event.clientX < box.left || event.clientX > box.right ||
        event.clientY < box.top || event.clientY > box.bottom) dialog.close();
  });
}
const download = document.querySelector('#download');
const source = document.querySelector('#source');
function openInstallLink() {
  if (!['#install', '#source'].includes(location.hash)) return;
  source.open = location.hash === '#source';
  if (!download.open) download.showModal();
  if (source.open) source.scrollIntoView({ block: 'start' });
  else download.scrollTop = 0;
}
download.addEventListener('close', () => {
  source.open = false;
  download.scrollTop = 0;
  if (['#source', '#install'].includes(location.hash)) history.replaceState(null, '', location.pathname + location.search);
});
openInstallLink();
window.addEventListener('hashchange', openInstallLink);

for (const button of document.querySelectorAll('.command button')) {
  const code = button.previousElementSibling;
  const label = button.getAttribute('aria-label');
  button.setAttribute('aria-live', 'polite');
  let reset;
  button.addEventListener('click', async () => {
    const command = code.textContent;
    try {
      await navigator.clipboard.writeText(command);
      if (command !== code.textContent) return;
      button.textContent = 'Copied';
    } catch {
      window.getSelection().selectAllChildren(code);
      button.textContent = 'Copy manually';
    }
    button.setAttribute('aria-label', button.textContent);
    clearTimeout(reset);
    reset = setTimeout(() => {
      button.textContent = 'Copy';
      button.setAttribute('aria-label', label);
    }, 2000);
  });
}
