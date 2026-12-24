const mode = document.querySelector('#mode');
const duration = document.querySelector('#length');
function updateCommand() {
  document.querySelector('#session').textContent = ['soundel', mode.value, duration.value].filter(Boolean).join(' ');
  document.querySelector('#session + button').textContent = 'Copy';
}
mode.addEventListener('change', updateCommand);
duration.addEventListener('change', updateCommand);
updateCommand();

for (const button of document.querySelectorAll('.command button')) {
  const code = button.previousElementSibling;
  button.setAttribute('aria-live', 'polite');
  let reset;
  button.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(code.textContent);
      button.textContent = 'Copied';
    } catch {
      window.getSelection().selectAllChildren(code);
      button.textContent = 'Copy manually';
    }
    clearTimeout(reset);
    reset = setTimeout(() => { button.textContent = 'Copy'; }, 2000);
  });
}
