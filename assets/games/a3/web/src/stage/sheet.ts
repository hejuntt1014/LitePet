import { fetchFile, shared } from '../assets.ts';
import { watched, whenWiped } from './kept.ts';

/**
 * 分层图集：SVG 开头的注释里写着每层的名字、范围和位置（art/pack.mjs 生成）。
 * 用的时候按显示尺寸整张栅格化，再逐层贴；尺寸换档才重画，所以放多大都清晰，平时又省。
 */
export interface Layer {
  /** 在画稿里的范围。 */
  x: number;
  y: number;
  w: number;
  h: number;
  /** 在图集里的位置。 */
  u: number;
  v: number;
  /** 转动的支点。 */
  pivot?: [number, number];
}
interface Raster {
  scale: number;
  image: HTMLCanvasElement;
  grey?: HTMLCanvasElement;
}
export type Brush = (name: string, part?: readonly [number, number, number, number]) => void;
const STEPS = [0.35, 0.5, 0.75, 1, 1.35, 1.8, 2.4];
/** 图比要画的大多少倍以内还能直接用；再大缩起来会闪。 */
const LOOSE = 2.3;

export class Sheet<Meta = unknown> {
  readonly layers = new Map<string, Layer>();
  /** 层名，从下到上。 */
  readonly order: string[] = [];
  readonly meta: Meta;
  private readonly source: string;
  private readonly width: number;
  private readonly height: number;
  private rasters: Raster[] = [];
  /** 备好过哪几档。缓存过画面的地方看它变没变，好换上更清楚的。 */
  private readonly made = new Set<number>();
  private readonly pending = new Map<number, Promise<void>>();
  /** 画面被清空过几回。 */
  private round = 0;

  constructor(
    text: string,
    /** 同时留几档大小：道具有远有近，要多留几档。 */
    private readonly keep = 2,
    /** 比屏幕上要的再清楚几倍。身子总在轻轻晃，每帧都要转着、缩着贴，照原大小存会发糊。 */
    private readonly fine = 1,
  ) {
    const end = text.indexOf('-->');
    if (!text.startsWith('<!--') || end < 0) throw new Error('图集缺少说明');
    const head = JSON.parse(text.slice(4, end)) as { size: [number, number]; layers: [string, ...number[]][] };
    this.meta = head as Meta;
    [this.width, this.height] = head.size;
    for (const [name, x, y, w, h, u, v, px, py] of head.layers) {
      this.order.push(name);
      this.layers.set(name, { x: x!, y: y!, w: w!, h: h!, u: u!, v: v!, pivot: px === undefined ? undefined : [px, py!] });
    }
    this.source = text.slice(end + 3).trimStart();
    whenWiped(() => {
      const steps = this.rasters.map(({ scale }) => scale);
      this.rasters = [];
      this.made.clear();
      this.pending.clear();
      this.round += 1;
      for (const step of steps) this.make(step).catch(() => undefined);
    });
  }

  get version(): number {
    return this.round * 100 + this.made.size;
  }

  /** 备好能按 scale 倍清晰显示的图集；没好之前先用手头最接近的。 */
  prepare(scale: number): Promise<void> {
    return this.make(scale * this.fine);
  }

  // Title, seating and close-ups may request the same layer while it decodes.
  private make(scale: number): Promise<void> {
    const step = STEPS.find((s) => s >= scale * 0.86) ?? STEPS.at(-1)!;
    if (this.rasters.some((r) => r.scale === step)) return Promise.resolve();
    const pending = this.pending.get(step);
    if (pending) return pending;
    const work = this.decode(step, this.round).finally(() => {
      if (this.pending.get(step) === work) this.pending.delete(step);
    });
    this.pending.set(step, work);
    return work;
  }

  private async decode(step: number, round: number): Promise<void> {
    const [w, h] = [Math.ceil(this.width * step), Math.ceil(this.height * step)];
    const svg = this.source.replace(/ width="\d+" height="\d+"/, ` width="${w}" height="${h}"`);
    const image = new Image(w, h);
    image.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
    await image.decode();
    if (round !== this.round) return;
    const canvas = watched(document.createElement('canvas'));
    canvas.width = w;
    canvas.height = h;
    canvas.getContext('2d')!.drawImage(image, 0, 0, w, h);
    this.rasters = [{ scale: step, image: canvas }, ...this.rasters].slice(0, this.keep);
    this.made.add(step);
  }
  private pick(scale: number): Raster | undefined {
    const want = Math.max(scale, STEPS[0]!);
    const off = ({ scale: has }: Raster) => (has < want * 0.86 ? 100 * (want / has) : has / want);
    let best: Raster | undefined;
    for (const raster of this.rasters) if (!best || off(raster) < off(best)) best = raster;
    if (!best || off(best) > LOOSE) this.make(want).catch(() => undefined);
    // 最近用过的排前面，挤掉的是最久没用的
    if (best && this.rasters[0] !== best) this.rasters = [best, ...this.rasters.filter((raster) => raster !== best)];
    return best;
  }

  /**
   * 按当前变换画出若干层时先取一支画笔：scale 是一个画稿单位对应的设备像素数。
   * 画的时候可以只取一块：[左, 上, 右, 下]，画稿坐标。
   */
  brush(c: CanvasRenderingContext2D, scale: number, grey = 0): Brush {
    const raster = this.pick(scale * this.fine);
    return (name, part) => {
      const layer = this.layers.get(name);
      if (!raster || !layer) return;
      const k = raster.scale;
      const x = Math.max(layer.x, part?.[0] ?? -Infinity);
      const y = Math.max(layer.y, part?.[1] ?? -Infinity);
      const w = Math.min(layer.x + layer.w, part?.[2] ?? Infinity) - x;
      const h = Math.min(layer.y + layer.h, part?.[3] ?? Infinity) - y;
      if (w <= 0 || h <= 0) return;
      const stamp = (image: HTMLCanvasElement) => c.drawImage(image, (layer.u + x - layer.x) * k, (layer.v + y - layer.y) * k, w * k, h * k, x, y, w, h);
      stamp(raster.image);
      if (grey > 0.01) {
        raster.grey ??= fade(raster.image);
        const alpha = c.globalAlpha;
        c.globalAlpha = alpha * grey;
        stamp(raster.grey);
        c.globalAlpha = alpha;
      }
    };
  }
}

/** 褪色版：掉线、托管时用。 */
export function fade(source: HTMLCanvasElement): HTMLCanvasElement {
  const canvas = document.createElement('canvas');
  canvas.width = source.width;
  canvas.height = source.height;
  const c = canvas.getContext('2d')!;
  c.drawImage(source, 0, 0);
  c.globalCompositeOperation = 'saturation';
  c.fillStyle = '#808080';
  c.fillRect(0, 0, canvas.width, canvas.height);
  c.globalCompositeOperation = 'source-over';
  c.fillStyle = 'rgba(120,132,160,.28)';
  c.fillRect(0, 0, canvas.width, canvas.height);
  c.globalCompositeOperation = 'destination-in';
  c.drawImage(source, 0, 0);
  return canvas;
}

export const loadSheet = <Meta = unknown>(url: string, onProgress?: (ratio: number) => void, keep?: number, fine?: number): Promise<Sheet<Meta>> =>
  shared(`sheet:${url}`, async () => new Sheet<Meta>(new TextDecoder().decode(await fetchFile(url, { onProgress })), keep, fine));
