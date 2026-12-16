// Servo 0.9 dismisses a select picker on the initial focus event.
// Focus before the default mousedown action opens the native picker.
document.addEventListener("pointerdown", event => {
  const target = event.target;
  if (event.isTrusted && event.button === 0 && target instanceof HTMLSelectElement &&
      !target.disabled && target !== document.activeElement) {
    target.focus({ preventScroll: true });
  }
}, true);
