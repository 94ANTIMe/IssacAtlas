// IsaacAtlas Journal — editorial blinds-slice launch film.
// Style reference: Motion Hub template dbKmJc4X (BlindsSlice / "Motion Journal"):
// warm paper + ink + vermilion, 12-column Swiss grid, giant display word with accent dot,
// 12 blade 3D rotateY flip with staggered spring physics, face lighting, film grain & vignette.
// Clean-room Standard scene implementation: all motion is a pure deterministic function of time.

const STAGE_W = 1920;
const STAGE_H = 1080;
const STRIPS = 12;
const COL = 160;
const FPS = 30;
const WAVE0 = 24; // frames before the first blade starts
const SPAN = 28; // stagger span across the 12 blades (t^0.78: dense toward the end)
const STEP = 2; // grain step in frames

// ── timeline (frames @ 30fps) ───────────────────────────────────────────────
const WAVE1_START_F = 54; // 1.80s  Page A -> Page B
const WAVE2_START_F = 199; // 6.63s  Page B -> Page C
const DURATION = 13;

const CREAM = '#fffaf3';
const INK = '#17130f';
const INK2 = '#5e554b';
const FONT_SANS =
  '"Segoe UI", "Helvetica Neue", Arial, "Microsoft YaHei UI", "Microsoft YaHei", "PingFang SC", sans-serif';
const FONT_MONO = '"Cascadia Mono", Consolas, "SF Mono", "JetBrains Mono", Menlo, monospace';

const DEFAULTS = {
  brand: 'IsaacAtlas',
  masthead: 'SAVE JOURNAL · 以撒的结合 忏悔+',
  issue: 'Nº 10 — 2026',
  chapterA: 'Chapter 01 — 只读存档',
  wordA: 'Read',
  bodyA: '打开存档，先看清缺口。\n717 件道具、641 项成就，\n34 名角色，一页对账。',
  chapterB: 'Chapter 02 — 目标反查',
  wordB: 'Plan',
  bodyB: '想拿哪件道具？\n从目标倒推前置步骤，\n把下一局安排明白。',
  chapterC: 'Chapter 03 — 离线百科',
  wordC: 'Atlas',
  bodyC: '中英文检索、筛选与试算，\n九个工作区，一个便携包。\nIsaacAtlas 1.0 · 离线可用。',
  accent: '#e5432d',
  paper: '#f3eee4',
};

const VALUE_KEYS = [
  'brand', 'masthead', 'issue',
  'chapterA', 'wordA', 'bodyA',
  'chapterB', 'wordB', 'bodyB',
  'chapterC', 'wordC', 'bodyC',
  'accent', 'paper',
];

// ── math helpers ────────────────────────────────────────────────────────────
const clamp01 = (x) => (x < 0 ? 0 : x > 1 ? 1 : x);

function bezier(x1, y1, x2, y2) {
  const ax = 1 - 3 * x2 + 3 * x1;
  const bx = 3 * x2 - 6 * x1;
  const cx = 3 * x1;
  const ay = 1 - 3 * y2 + 3 * y1;
  const by = 3 * y2 - 6 * y1;
  const cy = 3 * y1;
  const sx = (u) => ((ax * u + bx) * u + cx) * u;
  const sy = (u) => ((ay * u + by) * u + cy) * u;
  const dx = (u) => (3 * ax * u + 2 * bx) * u + cx;
  const solve = (x) => {
    let u = x;
    for (let i = 0; i < 8; i++) {
      const err = sx(u) - x;
      if (Math.abs(err) < 1e-7) return u;
      const d = dx(u);
      if (Math.abs(d) < 1e-6) break;
      u -= err / d;
    }
    let lo = 0;
    let hi = 1;
    u = x;
    for (let i = 0; i < 40; i++) {
      const v = sx(u);
      if (Math.abs(v - x) < 1e-7) break;
      if (v < x) lo = u;
      else hi = u;
      u = (lo + hi) / 2;
    }
    return u;
  };
  return (t) => (t <= 0 ? 0 : t >= 1 ? 1 : sy(solve(t)));
}

const EASE = {
  snappy: bezier(0.16, 1, 0.3, 1),
  out: bezier(0.22, 1, 0.36, 1),
  smooth: bezier(0.65, 0, 0.35, 1),
  linear: (t) => clamp01(t),
};

const ramp = (frame, start, dur, ease = EASE.snappy) =>
  ease(clamp01((frame - start) / Math.max(1e-6, dur)));

function hexToRgb(hex) {
  const clean = String(hex || '#000000').replace('#', '').trim();
  const full = clean.length === 3 ? clean.split('').map((c) => c + c).join('') : clean;
  const n = parseInt(full.slice(0, 6), 16);
  if (Number.isNaN(n)) return '0,0,0';
  return `${(n >> 16) & 255},${(n >> 8) & 255},${n & 255}`;
}
const alpha = (hex, a) => `rgba(${hexToRgb(hex)},${a})`;

function hash(n) {
  const x = Math.sin(n * 127.1 + 311.7) * 43758.5453123;
  return x - Math.floor(x);
}

// ── blinds-slice physics ────────────────────────────────────────────────────
const ZETA = 13 / (2 * Math.sqrt(75));
const OMEGA = Math.sqrt(75);
const OMEGA_D = OMEGA * Math.sqrt(1 - ZETA * ZETA);

const startOf = (i) => WAVE0 + Math.pow(i / (STRIPS - 1), 0.78) * SPAN;

// Under-damped spring 0 -> 1 (damping 13 / stiffness 75 / mass 1), ~5° overshoot.
function springAt(frame, start) {
  if (frame <= start) return 0;
  const dt = (frame - start) / FPS;
  const decay = Math.exp(-ZETA * OMEGA * dt);
  return 1 - decay * (Math.cos(OMEGA_D * dt) + (ZETA / Math.sqrt(1 - ZETA * ZETA)) * Math.sin(OMEGA_D * dt));
}

function angleAt(frame, i) {
  const s = startOf(i);
  return frame <= s ? 0 : 180 * springAt(frame, s);
}

// Unmask: the frame after the last blade has rested within 0.3° for 4 frames.
const UNMASK = (() => {
  for (let f = Math.floor(startOf(STRIPS - 1)); f < 260; f++) {
    let ok = true;
    for (let k = 0; k < 4; k++) {
      if (Math.abs(angleAt(f + k, STRIPS - 1) - 180) > 0.3) ok = false;
    }
    if (ok) return f;
  }
  return 80;
})();

// The accent dot is drawn separately, so strip any trailing period typed by the editor.
const normalizeWord = (word) => String(word || '').replace(/[.。]\s*$/, '');

// Giant word sizing: ~400px for short Latin words; CJK glyphs count double; shrink to stay on one line.
function giantWordSize(word) {
  let units = 1; // trailing accent dot
  for (const ch of normalizeWord(word)) units += /[\u2E80-\u9FFF\uF900-\uFAFF\uFF00-\uFFEF]/.test(ch) ? 1.9 : 1;
  return Math.round(400 * Math.min(1, 7.5 / Math.max(units, 1)));
}

// ── DOM helpers ─────────────────────────────────────────────────────────────
function el(tag, style = {}, text) {
  const node = document.createElement(tag);
  for (const k in style) node.style[k] = style[k];
  if (text !== undefined) node.textContent = text;
  return node;
}

function makeGrainTile(seed) {
  const size = 256;
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d');
  const img = ctx.createImageData(size, size);
  let s = (seed * 2654435761 + 97) >>> 0;
  const rnd = () => {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
    return s / 4294967296;
  };
  for (let i = 0; i < img.data.length; i += 4) {
    const v = Math.max(0, Math.min(255, 128 + (rnd() - 0.5) * 255));
    img.data[i] = v;
    img.data[i + 1] = v;
    img.data[i + 2] = v;
    img.data[i + 3] = 255;
  }
  ctx.putImageData(img, 0, 0);
  return canvas.toDataURL('image/png');
}

function pageSpec(tone, v) {
  const paper = v.paper || DEFAULTS.paper;
  const accent = v.accent || DEFAULTS.accent;
  if (tone === 'A') {
    return {
      bg: paper, ink: INK, sub: INK2, accent, dot: accent,
      line: alpha(INK, 0.07), markInk: INK, markCut: accent,
      chapter: v.chapterA, word: v.wordA, body: v.bodyA, folio: '01 / 03',
    };
  }
  if (tone === 'B') {
    return {
      bg: accent, ink: CREAM, sub: alpha(CREAM, 0.72), accent: INK, dot: INK,
      line: alpha(CREAM, 0.13), markInk: CREAM, markCut: INK,
      chapter: v.chapterB, word: v.wordB, body: v.bodyB, folio: '02 / 03',
    };
  }
  return {
    bg: paper, ink: INK, sub: INK2, accent, dot: accent,
    line: alpha(INK, 0.07), markInk: INK, markCut: accent,
    chapter: v.chapterC, word: v.wordC, body: v.bodyC, folio: '03 / 03',
  };
}

// Creates a full 1920×1080 editorial page instance and registers it for value updates.
function createPage(tone, registry) {
  const page = el('div', {
    position: 'absolute', left: '0px', top: '0px',
    width: `${STAGE_W}px`, height: `${STAGE_H}px`, overflow: 'hidden',
    background: DEFAULTS.paper,
  });

  // 12-column Swiss grid: hairline rules sit between the 160px columns (blades align to them).
  const grids = [];
  for (let i = 0; i < STRIPS - 1; i++) {
    const line = el('div', {
      position: 'absolute', left: `${(i + 1) * COL}px`, top: '0px', bottom: '0px', width: '1px',
      background: 'rgba(23,19,15,0.07)',
    });
    grids.push(line);
    page.append(line);
  }

  // Masthead: mark + brand wordmark, masthead copy, issue folio.
  const mast = el('div', {
    position: 'absolute', left: '96px', right: '96px', top: '92px',
    display: 'flex', alignItems: 'baseline',
  });
  const wm = el('div', { width: '480px', alignSelf: 'center', flexShrink: '0' });
  const wmInner = el('div', { display: 'flex', alignItems: 'center', gap: '14px', minWidth: '0' });
  const mark = el('div', { width: '48px', height: '48px', flexShrink: '0' });
  mark.innerHTML =
    '<svg width="48" height="48" viewBox="0 0 128 128" style="display:block;overflow:visible">' +
    '<rect x="6" y="6" width="54" height="54" rx="2"/>' +
    '<rect x="68" y="6" width="54" height="54" rx="2"/>' +
    '<rect x="6" y="68" width="54" height="54" rx="2"/>' +
    '<rect x="68" y="68" width="54" height="54" rx="2"/>' +
    '</svg>';
  const markRects = Array.from(mark.querySelectorAll('rect'));
  const brandEl = el('span', {
    fontFamily: FONT_SANS, fontSize: '30px', fontWeight: '700', lineHeight: '1',
    letterSpacing: '0.03em', whiteSpace: 'nowrap', color: INK, maxWidth: '404px',
    overflow: 'hidden', textOverflow: 'ellipsis', paddingBlock: '0.15em',
  });
  wmInner.append(mark, brandEl);
  wm.append(wmInner);

  const mastText = el('div', {
    flex: '1 1 0', minWidth: '0', paddingRight: '32px', whiteSpace: 'nowrap',
    overflow: 'hidden', textOverflow: 'ellipsis',
    fontFamily: FONT_SANS, fontSize: '28px', fontWeight: '500', letterSpacing: '-0.02em',
    lineHeight: '1.3', color: INK2,
  });
  const issueEl = el('div', {
    fontFamily: FONT_MONO, fontSize: '26px', fontWeight: '500', lineHeight: '1.3',
    whiteSpace: 'nowrap', color: INK2,
  });
  mast.append(wm, mastText, issueEl);
  page.append(mast);

  // Top rule (redrawn after every unmask with a snappy scaleX).
  const ruleEl = el('div', {
    position: 'absolute', left: '96px', right: '96px', top: '152px', height: '2px',
    background: INK, transform: 'scaleX(1)', transformOrigin: '0 50%',
  });
  page.append(ruleEl);

  // Chapter kicker + body copy, anchored in columns 8–12.
  const chapterBlock = el('div', {
    position: 'absolute', left: `${7 * COL}px`, top: '250px', width: `${4 * COL + 40}px`,
    color: INK,
  });
  const chapterEl = el('div', {
    fontFamily: FONT_SANS, fontSize: '28px', fontWeight: '800', letterSpacing: '0.2em',
    lineHeight: '1.3', textTransform: 'uppercase', color: DEFAULT_ACCENT(),
  });
  const bodyEl = el('div', {
    fontFamily: FONT_SANS, fontSize: '52px', fontWeight: '560', lineHeight: '1.14',
    letterSpacing: '-0.025em', marginTop: '26px', whiteSpace: 'pre-line',
    overflowWrap: 'anywhere', maxHeight: `${52 * 1.14 * 5}px`, overflow: 'hidden', color: INK,
  });
  chapterBlock.append(chapterEl, bodyEl);
  page.append(chapterBlock);

  // Giant display word + accent dot.
  const giantEl = el('div', {
    position: 'absolute', left: '84px', bottom: '156px', color: INK,
    fontFamily: FONT_SANS, fontSize: '400px', fontWeight: '850', letterSpacing: '-0.065em',
    lineHeight: '0.8', whiteSpace: 'nowrap',
  });
  const giantText = document.createTextNode('');
  const dotEl = el('span', { color: DEFAULT_ACCENT() }, '.');
  giantEl.append(giantText, dotEl);
  page.append(giantEl);

  const folioEl = el('div', {
    position: 'absolute', right: '96px', bottom: '168px', color: INK2,
    fontFamily: FONT_MONO, fontSize: '28px', fontWeight: '500', lineHeight: '1.3',
  });
  page.append(folioEl);

  registry.push({
    el: page, grids, markRects, brandEl, mastText, issueEl, ruleEl,
    chapterEl, bodyEl, giantEl, giantText, dotEl, folioEl,
  });
  return page;
}

function DEFAULT_ACCENT() {
  return DEFAULTS.accent;
}

// ── scene entry ─────────────────────────────────────────────────────────────
export default function ({ root, width, height, pixelRatio }) {
  void pixelRatio;
  root.style.position = 'relative';
  root.style.overflow = 'hidden';
  root.style.background = '#120d0a';

  const stage = el('div', {
    position: 'absolute', left: '0px', top: '0px',
    width: `${STAGE_W}px`, height: `${STAGE_H}px`,
    overflow: 'hidden', background: '#120d0a',
  });
  const camera = el('div', {
    position: 'absolute', inset: '0px', transformOrigin: '50% 50%',
    transform: 'scale(1)',
  });
  stage.append(camera);

  const pageInstances = []; // { tone, ...refs }

  function buildPage(tone) {
    const before = pageInstances.length;
    const pageEl = createPage(tone, pageInstances);
    const refs = pageInstances[before];
    refs.tone = tone;
    return refs;
  }

  const staticA = buildPage('A');
  const staticB = buildPage('B');
  const staticC = buildPage('C');

  function buildWave(fromTone, toTone) {
    const layer = el('div', { position: 'absolute', inset: '0px', display: 'none' });
    const groove = el('div', {
      position: 'absolute', inset: '0px',
      background: 'linear-gradient(180deg, #1d1712 0%, #120d0a 100%)',
    });
    const persp = el('div', {
      position: 'absolute', inset: '0px', perspective: '1900px', perspectiveOrigin: '50% 50%',
    });
    const strips = [];

    for (let i = 0; i < STRIPS; i++) {
      const x = i * COL;
      const strip = el('div', {
        position: 'absolute', left: `${x}px`, top: '0px', width: `${COL}px`, height: `${STAGE_H}px`,
        transformStyle: 'preserve-3d', transformOrigin: '50% 50%',
        transform: 'rotateY(0deg)',
      });

      const makeFace = (tone, rotated) => {
        const face = el('div', {
          position: 'absolute', inset: '0px',
          backfaceVisibility: 'hidden', WebkitBackfaceVisibility: 'hidden', overflow: 'hidden',
          transform: rotated ? 'rotateY(180deg)' : 'none',
        });
        const slice = el('div', { position: 'absolute', inset: '0px', overflow: 'hidden' });
        const offset = el('div', {
          position: 'absolute', left: `${-x}px`, top: '0px',
          width: `${STAGE_W}px`, height: `${STAGE_H}px`,
        });
        const page = buildPage(tone);
        offset.append(page.el);
        slice.append(offset);
        face.append(slice);

        const shade = el('div', {
          position: 'absolute', inset: '0px', display: 'none',
          background: 'rgba(20,12,6,0)',
        });
        const spec = el('div', {
          position: 'absolute', inset: '0px', display: 'none', mixBlendMode: 'screen',
          background: 'rgba(255,248,236,0)',
        });
        const edge = el('div', {
          position: 'absolute', top: '0px', bottom: '0px', width: '2px', display: 'none',
          background: 'rgba(255,250,240,0)',
        });
        face.append(shade, spec, edge);
        return { face, shade, spec, edge, lead: rotated ? 'right' : 'left' };
      };

      const front = makeFace(fromTone, false);
      const back = makeFace(toTone, true);
      strip.append(front.face, back.face);
      persp.append(strip);
      strips.push({ strip, front, back });
    }

    layer.append(groove, persp);
    return { layer, strips };
  }

  const wave1 = buildWave('A', 'B');
  const wave2 = buildWave('B', 'C');

  camera.append(staticA.el, staticB.el, staticC.el, wave1.layer, wave2.layer);
  staticB.el.style.display = 'none';
  staticC.el.style.display = 'none';

  // ── shared grain & vignette (one layer above every page) ──────────────────
  const vignette = el('div', {
    position: 'absolute', inset: '0px', pointerEvents: 'none',
    background:
      'radial-gradient(ellipse 72% 72% at 50% 46%, rgba(42,29,16,0) 50%, rgba(42,29,16,0.064) 77.5%, rgba(42,29,16,0.2) 100%), ' +
      'radial-gradient(ellipse 100% 100% at 50% 46%, rgba(42,29,16,0) 60%, rgba(42,29,16,0.12) 100%)',
  });

  const grainTiles = [];
  for (let i = 0; i < 6; i++) grainTiles.push(makeGrainTile(i + 1));
  const grain = el('div', {
    position: 'absolute', inset: '0px', pointerEvents: 'none',
    opacity: '0.06', mixBlendMode: 'overlay',
    backgroundImage: `url(${grainTiles[0]})`,
    backgroundSize: '256px 256px',
    backgroundRepeat: 'repeat',
    backgroundPosition: '0px 0px',
  });

  stage.append(vignette, grain);
  root.append(stage);

  // ── value application ─────────────────────────────────────────────────────
  let lastValuesKey = '';

  function applyValuesToDom(v) {
    for (const p of pageInstances) {
      const s = pageSpec(p.tone, v);
      p.el.style.background = s.bg;
      for (const g of p.grids) g.style.background = s.line;
      if (p.markRects.length === 4) {
        p.markRects[0].setAttribute('fill', s.markInk);
        p.markRects[1].setAttribute('fill', s.markInk);
        p.markRects[2].setAttribute('fill', s.markInk);
        p.markRects[3].setAttribute('fill', s.markCut);
      }
      p.brandEl.style.color = s.ink;
      p.brandEl.textContent = v.brand;
      p.mastText.style.color = s.sub;
      p.mastText.textContent = v.masthead;
      p.issueEl.style.color = s.sub;
      p.issueEl.textContent = v.issue;
      p.ruleEl.style.background = s.ink;
      p.chapterEl.style.color = s.accent;
      p.chapterEl.textContent = s.chapter;
      p.bodyEl.style.color = s.ink;
      p.bodyEl.textContent = s.body;
      p.giantEl.style.color = s.ink;
      p.giantEl.style.fontSize = `${giantWordSize(s.word)}px`;
      p.giantText.nodeValue = normalizeWord(s.word);
      p.dotEl.style.color = s.dot;
      p.folioEl.style.color = s.sub;
      p.folioEl.textContent = s.folio;
    }
  }

  function resolvedValues(values) {
    const out = {};
    for (const k of VALUE_KEYS) {
      const val = values && values[k];
      out[k] = typeof val === 'string' && val.trim() !== '' ? val : DEFAULTS[k];
    }
    return out;
  }

  // ── per-frame helpers ─────────────────────────────────────────────────────
  function setFaceLight(face, active, th, lead) {
    if (!active || th <= 0.05 || th >= 89.95) {
      face.shade.style.display = 'none';
      face.spec.style.display = 'none';
      face.edge.style.display = 'none';
      return;
    }
    const r = (th * Math.PI) / 180;
    const shade = 0.5 * Math.sin(r);
    const spec =
      0.22 *
      Math.max(0, Math.cos(((th - 35) * Math.PI) / 70)) *
      Math.sin(r * 2 > Math.PI ? Math.PI : r * 2);
    face.shade.style.display = 'block';
    face.shade.style.background =
      `linear-gradient(${lead === 'left' ? '90deg' : '270deg'}, ` +
      `rgba(20,12,6,${(shade * 0.7).toFixed(3)}) 0%, rgba(20,12,6,${shade.toFixed(3)}) 100%)`;
    if (spec > 0.005) {
      face.spec.style.display = 'block';
      face.spec.style.background = `rgba(255,248,236,${spec.toFixed(3)})`;
    } else {
      face.spec.style.display = 'none';
    }
    face.edge.style.display = 'block';
    face.edge[lead] = '0px';
    face.edge.style.background = `rgba(255,250,240,${(0.7 * Math.sin(r)).toFixed(3)})`;
  }

  function updateWave(wave, fLocal) {
    for (let i = 0; i < STRIPS; i++) {
      const th = angleAt(fLocal, i);
      const entry = wave.strips[i];
      entry.strip.style.transform = `rotateY(${(-th).toFixed(3)}deg)`;
      const front = th < 90;
      setFaceLight(entry.front, front && th > 0.05, th, 'left');
      const backTh = Math.min(90, Math.abs(180 - th));
      setFaceLight(entry.back, !front && Math.abs(180 - th) > 0.05, backTh, 'right');
    }
  }

  const show = (node, on) => {
    node.style.display = on ? 'block' : 'none';
  };

  let lastGrainK = -1;

  function prepareFrame(time, values) {
    const v = resolvedValues(values);
    const key = VALUE_KEYS.map((k) => v[k]).join('\u0001');
    if (key !== lastValuesKey) {
      applyValuesToDom(v);
      lastValuesKey = key;
    }

    const f = time * FPS;
    const w1Unmask = WAVE1_START_F + UNMASK;
    const w2Unmask = WAVE2_START_F + UNMASK;

    // Camera: slow push during holds, a gentle extra 1.4% push through each blinds wave.
    let cam;
    if (f < WAVE1_START_F) {
      cam = 1 + 0.006 * ramp(f, 0, WAVE0, EASE.smooth);
    } else {
      const waveStart = f < WAVE2_START_F ? WAVE1_START_F : WAVE2_START_F;
      const local = f - waveStart;
      cam =
        1 +
        0.006 +
        0.014 * ramp(local, WAVE0, 26, EASE.smooth) * (1 - ramp(local, 60, 34, EASE.smooth));
    }
    camera.style.transform = `scale(${cam.toFixed(5)})`;

    // Page / wave state machine.
    if (f < WAVE1_START_F) {
      show(staticA.el, true);
      show(staticB.el, false);
      show(staticC.el, false);
      show(wave1.layer, false);
      show(wave2.layer, false);
      staticA.ruleEl.style.transform = 'scaleX(1)';
    } else if (f < w1Unmask) {
      show(staticA.el, false);
      show(staticB.el, false);
      show(staticC.el, false);
      show(wave1.layer, true);
      show(wave2.layer, false);
      updateWave(wave1, f - WAVE1_START_F);
    } else if (f < WAVE2_START_F) {
      show(staticA.el, false);
      show(staticB.el, true);
      show(staticC.el, false);
      show(wave1.layer, false);
      show(wave2.layer, false);
      staticB.ruleEl.style.transform = `scaleX(${ramp(f - w1Unmask, 2, 20, EASE.snappy).toFixed(5)})`;
    } else if (f < w2Unmask) {
      show(staticA.el, false);
      show(staticB.el, false);
      show(staticC.el, false);
      show(wave1.layer, false);
      show(wave2.layer, true);
      updateWave(wave2, f - WAVE2_START_F);
    } else {
      show(staticA.el, false);
      show(staticB.el, false);
      show(staticC.el, true);
      show(wave1.layer, false);
      show(wave2.layer, false);
      staticC.ruleEl.style.transform = `scaleX(${ramp(f - w2Unmask, 2, 20, EASE.snappy).toFixed(5)})`;
    }

    // Living paper grain: shift tile every 2 frames.
    const k = Math.floor(f / STEP);
    if (k !== lastGrainK) {
      lastGrainK = k;
      const tile = 256;
      const ox = Math.floor(hash(k * 3 + 1) * tile);
      const oy = Math.floor(hash(k * 7 + 2) * tile);
      grain.style.backgroundImage = `url(${grainTiles[((k % 6) + 6) % 6]})`;
      grain.style.backgroundPosition = `${ox}px ${oy}px`;
    }
  }

  function dispose() {
    stage.remove();
  }

  return { prepareFrame, dispose };
}
