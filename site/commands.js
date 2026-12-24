const mode = document.querySelector('#mode');
const duration = document.querySelector('#length');
const source = document.querySelector('#source');
function revealSource() {
  if (location.hash === '#source') source.open = true;
}
revealSource();
window.addEventListener('hashchange', revealSource);

function updateCommand() {
  const session = document.querySelector('#session');
  const flags = document.createElement('span');
  flags.textContent = duration.value;
  session.replaceChildren('~/.local/bin/soundel ' + mode.value);
  if (duration.value) session.append(' ', flags);
  session.nextElementSibling.textContent = 'Copy';
  session.nextElementSibling.setAttribute('aria-label', 'Copy session command');
}
mode.addEventListener('change', updateCommand);
duration.addEventListener('change', updateCommand);
updateCommand();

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
