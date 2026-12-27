import { describe, expect, it, vi } from 'vitest';
import {
  attachWebGlContextListeners,
  watchWebGpuDeviceLost,
  type WebGpuLostInfoLike,
} from './context-loss.js';

describe('GPU context-loss recovery helpers (AUD-014)', () => {
  it('handles webglcontextlost, webglcontextrestored, and detaches listeners cleanly', () => {
    const handlers = new Map<string, EventListener>();
    const fakeCanvas = {
      addEventListener: vi.fn((type: string, listener: EventListenerOrEventListenerObject) => {
        if (typeof listener === 'function') {
          handlers.set(type, listener);
        }
      }),
      removeEventListener: vi.fn((type: string) => {
        handlers.delete(type);
      }),
    };
    const onContextLost = vi.fn();
    const onContextRestored = vi.fn();

    const detach = attachWebGlContextListeners(fakeCanvas, {
      onContextLost,
      onContextRestored,
    });

    const preventDefault = vi.fn();
    const lostEvent = { preventDefault } as unknown as Event;
    handlers.get('webglcontextlost')?.(lostEvent);
    expect(preventDefault).toHaveBeenCalledTimes(1);
    expect(onContextLost).toHaveBeenCalledTimes(1);
    expect(onContextLost.mock.calls[0]?.[0]).toContain('WebGL');

    handlers.get('webglcontextrestored')?.({} as Event);
    expect(onContextRestored).toHaveBeenCalledTimes(1);

    detach();
    expect(fakeCanvas.removeEventListener).toHaveBeenCalledTimes(2);
    expect(handlers.size).toBe(0);
  });

  it('reports unexpected WebGPU device loss and ignores intentional teardown', async () => {
    let resolveUnexpected: (info: WebGpuLostInfoLike) => void = () => undefined;
    const unexpectedLost = new Promise<WebGpuLostInfoLike>((resolve) => {
      resolveUnexpected = resolve;
    });
    const onContextLost = vi.fn();
    watchWebGpuDeviceLost(
      { lost: unexpectedLost },
      { onContextLost, onContextRestored: vi.fn() },
      () => false,
    );
    resolveUnexpected({ reason: 'unknown', message: 'GPU reset' });
    await unexpectedLost;
    await Promise.resolve();
    expect(onContextLost).toHaveBeenCalledTimes(1);
    expect(onContextLost.mock.calls[0]?.[0]).toContain('GPU reset');

    let resolveDestroyed: (info: WebGpuLostInfoLike) => void = () => undefined;
    const destroyedLost = new Promise<WebGpuLostInfoLike>((resolve) => {
      resolveDestroyed = resolve;
    });
    const onDestroyedLost = vi.fn();
    watchWebGpuDeviceLost(
      { lost: destroyedLost },
      { onContextLost: onDestroyedLost, onContextRestored: vi.fn() },
      () => false,
    );
    resolveDestroyed({ reason: 'destroyed', message: 'disposed' });
    await destroyedLost;
    await Promise.resolve();
    expect(onDestroyedLost).not.toHaveBeenCalled();

    let resolveAfterDispose: (info: WebGpuLostInfoLike) => void = () => undefined;
    const disposedLost = new Promise<WebGpuLostInfoLike>((resolve) => {
      resolveAfterDispose = resolve;
    });
    const onDisposedLost = vi.fn();
    watchWebGpuDeviceLost(
      { lost: disposedLost },
      { onContextLost: onDisposedLost, onContextRestored: vi.fn() },
      () => true,
    );
    resolveAfterDispose({ reason: 'unknown', message: 'late' });
    await disposedLost;
    await Promise.resolve();
    expect(onDisposedLost).not.toHaveBeenCalled();
  });
});
