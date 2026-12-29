/** The offline bundle has no external asset URLs. Decode only embedded files. */
export interface LoadOptions {
  onProgress?: (ratio: number) => void;
}

const cache = new Map<string, Promise<unknown>>();

export async function fetchFile(url: string, { onProgress }: LoadOptions = {}): Promise<ArrayBuffer> {
  if (!url.startsWith('data:')) throw new Error('仅支持内置素材');
  const i = url.indexOf(',');
  if (i < 0) throw new Error('素材数据不完整');
  const header = url.slice(0, i);
  const body = url.slice(i + 1);
  let result: ArrayBuffer;
  if (header.endsWith(';base64')) {
    const source = atob(body);
    const bytes = new Uint8Array(source.length);
    for (let i = 0; i < source.length; ++i) bytes[i] = source.charCodeAt(i);
    if (header.includes(';compression=gzip;')) {
      if (typeof DecompressionStream === 'undefined') throw new Error('请更新 WebView2 以显示海岛动画。');
      const unpacked = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'));
      result = await new Response(unpacked).arrayBuffer();
    } else result = bytes.buffer;
  } else result = new TextEncoder().encode(decodeURIComponent(body)).buffer;
  onProgress?.(1);
  return result;
}

/** 同一个 key 只做一次；失败不留在缓存里。 */
export function shared<T>(key: string, make: () => Promise<T>): Promise<T> {
  const known = cache.get(key) as Promise<T> | undefined;
  if (known) return known;
  const made = make();
  cache.set(key, made);
  made.catch(() => {
    if (cache.get(key) === made) cache.delete(key);
  });
  return made;
}

/** 一组素材的合并进度。 */
export class Progress {
  private readonly parts = new Map<string, number>();
  private readonly report: (ratio: number) => void;

  constructor(report: (ratio: number) => void) {
    this.report = report;
  }

  track(key: string): (ratio: number) => void {
    this.parts.set(key, 0);
    return (ratio) => {
      this.parts.set(key, Math.max(ratio, this.parts.get(key) ?? 0));
      const values = [...this.parts.values()];
      this.report(values.reduce((a, b) => a + b, 0) / values.length);
    };
  }
}
