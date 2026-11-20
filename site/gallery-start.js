try {
  await window.rascalIsolation;
  await import('./gallery.js');
} catch (error) {
  for (const loader of document.querySelectorAll('.logo-loader')) loader.remove();
  const message = document.createElement('pre');
  message.setAttribute('role', 'alert');
  message.textContent = `Cannot start the examples: ${error.message}`;
  document.querySelector('main').prepend(message);
}
