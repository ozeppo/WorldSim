// Rasterises the SVG sprites into one texture atlas.
const files = import.meta.glob('../sprites/*.svg', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;

export const CELL = 128;
export const COLS = 8;
export const index: Record<string, number> = {};

const SKIN = [['#e2b48c', '#d8a77f', '#e8bd97'], ['#b97f56', '#a97149', '#c58b61'], ['#7d5138', '#70462f', '#8a5b40']];

export async function buildAtlas(): Promise<HTMLCanvasElement> {
  const list: [string, string][] = [];
  for (const [path, svg] of Object.entries(files)) {
    const name = path.split('/').pop()!.replace('.svg', '');
    if (['man', 'woman', 'child'].includes(name)) {
      // People come in several skin tones.
      SKIN.forEach((tone, k) => list.push([name + k, SKIN[0].reduce((s, c, i) => s.replaceAll(c, tone[i]), svg)]));
    } else list.push([name, svg]);
  }
  const canvas = document.createElement('canvas');
  canvas.width = CELL * COLS;
  canvas.height = CELL * Math.ceil(list.length / COLS);
  const g = canvas.getContext('2d')!;
  await Promise.all(list.map(async ([name, svg], i) => {
    index[name] = i;
    const img = new Image();
    img.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
    await img.decode();
    // A margin keeps neighbours from bleeding in when the atlas is scaled down.
    g.drawImage(img, (i % COLS) * CELL + 6, Math.floor(i / COLS) * CELL + 6, CELL - 12, CELL - 12);
  }));
  return canvas;
}

/** The same drawing as an inline image for panels, with the flag colour filled in. */
export function picture(name: string, color = '#8fe3b0', dark = '#5fae80') {
  const svg = files[`../sprites/${name}.svg`] ?? '';
  return `<img class="pic" alt="" src="data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg.replaceAll('#f0f"', color + '"').replaceAll('#b400b4', dark))}">`;
}
