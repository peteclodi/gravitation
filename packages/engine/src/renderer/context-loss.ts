import type { GraphicsContextCallbacks } from '../domain/ports.js';

export interface WebGpuLostInfoLike {
  readonly reason?: string;
  readonly message?: string;
}

export interface WebGpuDeviceLike {
  readonly lost?: Promise<WebGpuLostInfoLike>;
}

/**
 * Attaches `webglcontextlost` and `webglcontextrestored` listeners to a canvas
 * and returns a cleanup function that removes both listeners.
 */
export function attachWebGlContextListeners(
  canvas: Pick<HTMLCanvasElement, 'addEventListener' | 'removeEventListener'>,
  callbacks: GraphicsContextCallbacks,
): () => void {
  const onLost = (event: Event): void => {
    event.preventDefault();
    callbacks.onContextLost(
      'WebGL graphics context was lost. Waiting for GPU recovery or reload to restore.',
    );
  };
  const onRestored = (): void => {
    callbacks.onContextRestored();
  };

  canvas.addEventListener('webglcontextlost', onLost, false);
  canvas.addEventListener('webglcontextrestored', onRestored, false);

  return () => {
    canvas.removeEventListener('webglcontextlost', onLost, false);
    canvas.removeEventListener('webglcontextrestored', onRestored, false);
  };
}

/**
 * Observes WebGPU `device.lost` when present and invokes `onContextLost`
 * unless the device was intentionally destroyed during teardown.
 */
export function watchWebGpuDeviceLost(
  device: WebGpuDeviceLike | null | undefined,
  callbacks: GraphicsContextCallbacks,
  isDisposed: () => boolean,
): void {
  if (device?.lost === undefined) {
    return;
  }
  void device.lost.then((info) => {
    if (isDisposed() || info.reason === 'destroyed') {
      return;
    }
    const detail =
      typeof info.message === 'string' && info.message.trim().length > 0
        ? ` (${info.message.trim()})`
        : '';
    callbacks.onContextLost(
      `WebGPU device was lost${detail}. Reload the simulator to restore rendering.`,
    );
  });
}
