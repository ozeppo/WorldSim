// Drives the built page in Chromium. Needs Playwright (npm i -D playwright) and `npm run build` first.
// Pass a folder as an argument to also save screenshots there.
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
const { chromium } = createRequire(import.meta.url)('playwright');
const page_ = new URL('../dist/index.html', import.meta.url).href, shots = process.argv[2];
const browser = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
const errors = [];
async function open(options) {
  const p = await (await browser.newContext(options)).newPage();
  p.setDefaultTimeout(25000);
  p.on('pageerror', e => errors.push(e.stack));
  p.on('console', m => m.type() === 'error' && !/fonts\.g/.test(m.text() + m.location().url) && errors.push(m.text()));
  await p.goto(page_);
  await settled(p);
  await p.evaluate(() => { worldsim.state.playing = false; });
  return p;
}
const settled = p => p.waitForFunction(() => window.worldsim && worldsim.state.seek === null && document.querySelector('#veil').hidden);
const press = (p, sel) => p.evaluate(s => document.querySelector(s).click(), sel);
const shot = async (p, name) => { if (shots) { await p.waitForTimeout(500); await p.screenshot({ path: `${shots}/${name}.png` }); } };
const hash = p => p.evaluate(() => String(worldsim.engine.x.hash()));

async function desktop() {
  const p = await open({ viewport: { width: 1280, height: 780 } });
  assert.equal(await p.textContent('#year'), 'Rok 41');
  await shot(p, 'start');
  const before = await hash(p), tick = await p.evaluate(() => worldsim.engine.tick);

  // Going back and forth in time arrives at the very same world.
  await p.evaluate(() => worldsim.jump(360 * 12 + 5));
  await settled(p);
  assert.equal(await p.textContent('#year'), 'Rok 13');
  await p.evaluate(t => worldsim.jump(t), tick);
  await settled(p);
  assert.equal(await hash(p), before);

  // Causes: open a chain from the chronicle.
  await press(p, '#panel [data-chain]');
  assert.match(await p.textContent('#panel h2'), /Skąd się to wzięło/);
  await shot(p, 'chain');

  // Settlement and person panels.
  await press(p, '[data-tab=world]');
  await press(p, '#panel [data-town]');
  assert.match(await p.textContent('#inspect'), /Rynek/);
  await shot(p, 'town');
  assert.match(await p.textContent('#inspect'), /Język: \S/);
  assert.match(await p.textContent('#panel'), /Języki[\s\S]*Klimat i choroby/);
  assert.doesNotMatch(await p.textContent('#panel') + await p.textContent('#inspect'), /undefined|NaN/);
  for (const [v, name] of [['7', 'languages'], ['8', 'faiths'], ['9', 'diseases']]) {
    await p.selectOption('#layer', v);
    assert.ok((await p.textContent('#legend')).length > 3, name);
    await shot(p, name);
  }
  await p.selectOption('#layer', '0');
  await press(p, '[data-do=random]');
  assert.match(await p.textContent('#inspect'), /Dlaczego|W drodze|Szuka|Wiezie|Wraca|Maszeruje|Przeprowadza/);
  await p.evaluate(() => { worldsim.view.cam.scale = 40; });
  await shot(p, 'person');

  // Save, make another world, load the first one back.
  await press(p, '[data-do=save]');
  await p.waitForFunction(() => document.querySelector('[data-do=save]')?.textContent !== 'Zapisz świat');
  await press(p, '[data-tab=new]');
  await p.fill('#f-seed', '77');
  await p.evaluate(() => document.querySelector('form').requestSubmit());
  await p.waitForFunction(() => worldsim.state.world.seed === 77 && document.querySelector('#veil').hidden);
  await press(p, '[data-tab=new]');
  await press(p, '[data-do=load]');
  await p.waitForFunction(() => worldsim.state.world.seed !== 77);
  await p.evaluate(() => { worldsim.state.playing = false; });
  assert.ok(await p.evaluate(() => worldsim.engine.tick) >= tick);

  await p.evaluate(() => { const v = worldsim.view; worldsim.state.tab = worldsim.state.pick = null; v.cam.scale = 2.6; v.cam.x = 240; v.cam.y = 160; });
  for (const [v, name] of [['0', 'terrain'], ['2', 'nations'], ['3', 'climate'], ['5', 'furnaces']]) { await p.selectOption('#layer', v); await shot(p, name); }
  await p.selectOption('#layer', '4');
  await p.evaluate(() => { worldsim.view.cam.scale = 14; });
  await shot(p, 'lodes');
}
async function phone() {
  const p = await open({ viewport: { width: 390, height: 780 }, deviceScaleFactor: 1, hasTouch: true, isMobile: true });
  assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'page is wider than the screen');
  // A tap on a settlement opens it.
  const [x, y] = await p.evaluate(() => { const s = worldsim.state.world.settlements[0], v = worldsim.view; v.cam.x = s.x + 1; v.cam.y = s.y + 1; v.cam.scale = 6; return [innerWidth / 2, innerHeight / 2]; });
  await p.touchscreen.tap(x, y);
  await p.waitForFunction(() => !document.querySelector('#inspect').hidden);
  await shot(p, 'phone');
}
try {
  await Promise.all([desktop(), phone()]);
  assert.deepEqual(errors, []);
  console.log('browser: ok');
} finally { await browser.close(); }
