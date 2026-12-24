// Lets the C code wait for the browser's next animation frame (vsync), through
// Asyncify. emscripten_sleep() uses setTimeout, which drifts and jitters.
addToLibrary({
  a2_wait_frame__sig: 'v',
  a2_wait_frame__async: 'auto',
  a2_wait_frame: (sync) => {
    if (sync) return;
    window.__a2frames = (window.__a2frames || 0) + 1;
    return new Promise(resolve => requestAnimationFrame(() => resolve()));
  },
});
