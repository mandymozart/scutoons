// deck-camera-worker.ts (#1215 U13): the tracker worker's factory for the live deck's controls. It sits beside the worker
// entry so the URL is its own; `new Worker(new URL(...))` is the pattern Vite bundles, and the worker is classic (no
// `type: 'module'`): tasks-vision's wasm loader installs `ModuleFactory` through `importScripts`, which a module worker
// lacks (U5's finding). One factory call per start: `cameraTracker` makes a fresh worker each time.
export const cameraWorker = () => () => new Worker(new URL('./deck-camera.worker.ts', import.meta.url));
