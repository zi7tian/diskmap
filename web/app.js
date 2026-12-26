'use strict';
/* DiskMap 前端：嵌套方框树图（squarified treemap）+ 重要程度着色。
   主题和颜色计算在 themes.js，动画的公共部分在 motion.js。 */

const TOKEN = window.DISKMAP_TOKEN;
const $ = (id) => document.getElementById(id);
const RUNNING = 1, CACHE = 5, AGENT = 7;
const LEGEND_ORDER = [0, 1, 2, 3, 4, 5, AGENT, 6];   // “其他”放在最后
const HDR = 18;            // 文件夹标题栏高度
const MIN_PX_AREA = 24;    // 小于该像素面积的项目由后端合并

const S = {
  meta: null, status: null,
  fullIndex: false, largest: null, largestRequest: null, navigation: null, visits: 0,
  agents: null, agentsRequest: null, openTool: null, allTools: false,
  savedScans: [], savedListSeq: 0, openingSaved: false, scanRevision: 0,
  root: null, viewPath: null, tree: null, totals: null,
  drawList: [], hover: null, selected: null, selectedPath: null,
  hl: null, pinned: null,   // 突出显示：类别编号，或 'tool:编号' 表示某个 AI 工具
  W: 0, H: 0, dpr: 1, mouse: null,
  fetchSeq: 0, lastLive: 0, liveBusy: false, pollTimer: 0, wasScanning: false,
};

/* ---- 界面语言：L(中文, English)；静态文字见 index.html 的 data-en / data-only ---- */
let LANG = window.DISKMAP_LANG === 'en' ? 'en' : 'zh';
const L = (zh, en) => (LANG === 'en' ? en : zh);
const pl = (n, one, many) => (n === 1 ? one : (many || `${one}s`));
const cap = (s) => s.charAt(0).toUpperCase() + s.slice(1);
const ORIG = new WeakMap();
function orig(el) {
  let o = ORIG.get(el);
  if (!o) {
    o = { text: el.textContent, title: el.getAttribute('title'), aria: el.getAttribute('aria-label') };
    ORIG.set(el, o);
  }
  return o;
}
function applyStaticLang() {
  const root = document.documentElement;
  root.dataset.lang = LANG;
  root.lang = LANG === 'en' ? 'en' : 'zh-CN';
  document.title = L('DiskMap 磁盘地图', 'DiskMap');
  const en = LANG === 'en';
  // 先记下中文原文（第一次调用时页面上还是中文），再替换
  document.querySelectorAll('[data-en], [data-en-title], [data-en-aria-label]').forEach(orig);
  document.querySelectorAll('[data-en]').forEach((el) => { el.textContent = en ? el.dataset.en : orig(el).text; });
  document.querySelectorAll('[data-en-title]').forEach((el) => { el.title = en ? el.dataset.enTitle : orig(el).title; });
  document.querySelectorAll('[data-en-aria-label]').forEach((el) => {
    el.setAttribute('aria-label', en ? el.dataset.enAriaLabel : orig(el).aria);
  });
}

const map = $('map'), overlay = $('overlay');
const ctx = map.getContext('2d', { alpha: false });
const octx = overlay.getContext('2d');

/* ================================================================ 工具 */
async function api(path, body) {
  const opts = { headers: { 'X-DiskMap-Token': TOKEN } };
  if (body !== undefined) {
    opts.method = 'POST';
    opts.headers['Content-Type'] = 'application/json';
    opts.body = JSON.stringify(body);
  }
  const r = await fetch(path, opts);
  const data = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(data.error || L(`请求失败（${r.status}）`, `Request failed (${r.status})`));
  return data;
}

function fmtBytes(n) {
  if (n == null) return '—';
  if (n < 1024) return `${Math.round(n)} B`;
  const u = ['KB', 'MB', 'GB', 'TB', 'PB'];
  let i = -1;
  do { n /= 1024; i++; } while (n >= 1024 && i < u.length - 1);
  return `${n >= 100 ? n.toFixed(0) : n >= 10 ? n.toFixed(1) : n.toFixed(2)} ${u[i]}`;
}
const fmtInt = (n) => (n || 0).toLocaleString(LANG === 'en' ? 'en-US' : 'zh-CN');
function pct(a, b) {
  if (!b) return '0%';
  const p = (a / b) * 100;
  if (p > 0 && p < 0.1) return '<0.1%';
  return `${p >= 10 ? p.toFixed(0) : p.toFixed(1)}%`;
}
const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const clsVar = (id) => `var(--c-${CLASS_KEYS[id]})`;

/* ---- 路径：Linux/macOS 用 /，Windows 用 \ 且根目录形如 C:\ ---- */
let SEP = '/';
const isRootPath = (p) => p === SEP || /^[A-Za-z]:\\$/.test(p);
const joinPath = (p, n) => (p.endsWith(SEP) ? p + n : p + SEP + n);
function parentPath(p) {
  if (isRootPath(p)) return p;
  const i = p.lastIndexOf(SEP);
  if (i < 0) return p;
  const par = p.slice(0, i);
  if (par === '') return SEP;
  if (/^[A-Za-z]:$/.test(par)) return par + SEP;
  return par;
}
/* anc 的直接子路径中，通向 desc 的那一个 */
function childToward(anc, desc) {
  const rel = desc.slice(anc.endsWith(SEP) ? anc.length : anc.length + 1);
  return joinPath(anc, rel.split(SEP)[0]);
}

/* ---- 各系统不同的提示文字 ---- */
const OS_TEXT = {
  linux: {
    elevate: ['用 sudo 运行可扫描全部', 'run with sudo to scan everything'],
    hint: ['普通用户无法读取部分系统文件夹，用 <code>sudo</code> 运行可扫描全部内容。',
      'Some system folders are not readable as a normal user; run with <code>sudo</code> to scan everything.'],
    system: ['系统文件：请通过包管理器卸载对应软件，而不是直接删除。',
      'System files: uninstall the software with the package manager instead of deleting files.'],
  },
  macos: {
    elevate: ['在「隐私与安全性 → 完全磁盘访问权限」中允许 DiskMap 可扫描更多',
      'allow DiskMap under Privacy & Security → Full Disk Access to scan more'],
    hint: ['部分文件夹受 macOS 隐私保护。在「系统设置 → 隐私与安全性 → 完全磁盘访问权限」中添加 DiskMap 后可以扫描更多内容。',
      'Some folders are protected by macOS privacy settings. Add DiskMap under System Settings → Privacy & Security → Full Disk Access to scan more.'],
    system: ['系统或应用程序文件：卸载应用请把它从「应用程序」拖到废纸篓；系统文件不要改动。',
      'System or application files: to uninstall an app, drag it from Applications to the Trash; leave system files alone.'],
  },
  windows: {
    elevate: ['右键「以管理员身份运行」可扫描全部', 'right-click → Run as administrator to scan everything'],
    hint: ['部分系统文件夹需要管理员权限才能读取。右键 DiskMap 选择「以管理员身份运行」可扫描全部内容。',
      'Some system folders need administrator rights. Right-click DiskMap and choose Run as administrator to scan everything.'],
    system: ['系统或程序文件：请在「设置 → 应用 → 已安装的应用」中卸载对应程序，而不是直接删除。',
      'System or program files: uninstall the program in Settings → Apps → Installed apps instead of deleting files.'],
  },
};
function osText() {
  const t = OS_TEXT[(S.meta && S.meta.os) || 'linux'] || OS_TEXT.linux;
  return Object.fromEntries(Object.entries(t).map(([k, v]) => [k, L(v[0], v[1])]));
}

let toastTimer = 0;
function toast(msg, ms = 2600) {
  const t = $('toast');
  t.hidden = true;
  t.textContent = msg;
  t.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { t.hidden = true; }, ms);
}

/* ---- 把"用户正在看什么"告诉后台，供 AI 助手读取 ----
   立即发送（不用定时器防抖：后台窗口里的定时器可能被浏览器大幅推迟），并保证按顺序到达 */
let uiStateChain = Promise.resolve();
function reportUiState() {
  const sel = S.selected && S.selected.t !== 'a' ? S.selected.path : null;
  const body = { view: S.viewPath, selected: sel, pinned: typeof S.pinned === 'number' ? CLASS_KEYS[S.pinned] : null };
  uiStateChain = uiStateChain.then(() => api('/api/ui-state', body)).catch(() => {});
}

/* ================================================================ 配色 */
let PAL = null;
function buildPalette() {
  const { ui, cls, dark } = Theme.current;
  const base = dark ? ui.map : ui.sheet;
  const tone = (light, night) => (dark ? night : light);
  const font = getComputedStyle(document.documentElement).getPropertyValue('--font').trim() || 'sans-serif';
  PAL = {
    dark, font, mapBg: ui.map, text: ui.text, muted: ui.muted, faint: ui.faint, sheet: ui.sheet,
    cls: cls.map((color) => {
      // 同一类别里按扩展名分几档深浅，相邻的不同文件更容易分开
      const file = [-2, -1, 0, 1, 2].map((step) => Color.lighten(color, step * 0.022));
      return {
        base: color, file, fileText: file.map(Color.ink),
        dirBg: Color.tint(color, base, tone(0.1, 0.15)),
        dirBg2: Color.tint(color, base, tone(0.17, 0.21)),
        dirHead: Color.tint(color, base, tone(0.28, 0.36)),
        dirLine: Color.tint(color, base, tone(0.42, 0.48)),
        dirText: Color.mix(ui.text, color, 0.88),
        hatch: Color.tint(color, base, tone(0.5, 0.54)),
        pat: null,
      };
    }),
    sel: dark ? '#ffffff' : '#0b0b0c',
    selHalo: dark ? 'rgba(0,0,0,.75)' : 'rgba(255,255,255,.9)',
    hover: dark ? 'rgba(255,255,255,.85)' : 'rgba(0,0,0,.72)',
    hoverParent: dark ? 'rgba(255,255,255,.3)' : 'rgba(0,0,0,.28)',
  };
}

function hatchPattern(g, P, dpr) {
  if (P.pat) return P.pat;
  const sz = Math.round(6 * dpr);
  const c = document.createElement('canvas');
  c.width = c.height = sz;
  const p = c.getContext('2d');
  p.fillStyle = P.dirBg2;
  p.fillRect(0, 0, sz, sz);
  p.strokeStyle = P.hatch;
  p.lineWidth = 1.3 * dpr;
  p.beginPath();
  p.moveTo(-1, sz + 1); p.lineTo(sz + 1, -1);
  p.moveTo(-1, 1); p.lineTo(1, -1);
  p.moveTo(sz - 1, sz + 1); p.lineTo(sz + 1, sz - 1);
  p.stroke();
  P.pat = g.createPattern(c, 'repeat');
  P.pat.setTransform?.(new DOMMatrix().scale(1 / dpr));
  return P.pat;
}

function extVariant(name) {
  const i = name.lastIndexOf('.');
  if (i <= 0) return 2;
  let h = 0;
  for (let k = i + 1; k < name.length; k++) h = (h * 31 + name.charCodeAt(k)) | 0;
  return Math.abs(h) % 5;
}

/* ================================================================ 布局 */
function squarify(items, x, y, w, h, place) {
  let total = 0;
  for (const it of items) total += it.s;
  if (total <= 0 || w <= 0 || h <= 0) return;
  const scale = (w * h) / total;
  let i = 0;
  while (i < items.length) {
    const short = Math.min(w, h);
    const sh2 = short * short;
    let j = i, rowSum = 0, worst = Infinity;
    const maxA = items[i].s * scale;
    while (j < items.length) {
      const a = items[j].s * scale;
      const ns = rowSum + a;
      const s2 = ns * ns;
      const r = Math.max((sh2 * maxA) / s2, s2 / (sh2 * a));
      if (j > i && r > worst) break;
      rowSum = ns; worst = r; j++;
    }
    if (j === items.length) {          // 最后一行：铺满剩余空间，避免浮点误差留缝
      rowSum = 0;
      for (let k = i; k < j; k++) rowSum += items[k].s * scale;
    }
    if (w >= h) {
      const cw = Math.min(w, rowSum / h);
      let yy = y;
      for (let k = i; k < j; k++) {
        const nh = (items[k].s * scale) / cw;
        place(items[k], x, yy, cw, k === j - 1 ? y + h - yy : nh);
        yy += nh;
      }
      x += cw; w -= cw;
    } else {
      const rh = Math.min(h, rowSum / w);
      let xx = x;
      for (let k = i; k < j; k++) {
        const nw = (items[k].s * scale) / rh;
        place(items[k], xx, y, k === j - 1 ? x + w - xx : nw, rh);
        xx += nw;
      }
      y += rh; h -= rh;
    }
    i = j;
  }
}

function prep(node, parent, path, view) {
  node.parent = parent;
  node.path = path;
  if (node.ch) {
    let ordinal = 0;
    for (const c of node.ch) {
      if (view && c.t === 'a') {
        // 两种合并块的旧字段可能完全相等，按原始 ch 中合并块的次序区分。
        c.group = { view, ordinal: ordinal++ };
        const key = [c.group.ordinal, c.k, c.s, c.c, view.threshold, node.nf, node.nd].join(':');
        prep(c, node, `${path}${SEP}\u0000${key}`, view);
      } else {
        prep(c, node, c.t === 'a' ? `${path}${SEP}\u0000${c.k}` : joinPath(path, c.n), view);
      }
    }
  }
}

let layoutVersion = 0;
function layout() {
  layoutVersion++;
  S.drawList = S.tree && S.W > 0 && S.H > 0 ? arrange(S.tree, S.W, S.H) : [];
}

/** 排好一棵树的全部方框，返回绘制顺序：上级总在下级前面。 */
function arrange(tree, W, H) {
  const list = [];
  place(tree, 0, 0, W, H, 0, list);
  return list;
}

function place(n, x, y, w, h, depth, list) {
  n.x = x; n.y = y; n.w = w; n.h = h; n.depth = depth; n.hdr = 0; n.kids = null; n.from = null;
  n.layoutVersion = layoutVersion;
  list.push(n);
  if (n.t !== 'd' || !n.ch || w < 7 || h < 7) return;
  const hdr = w >= 40 && h >= 38 ? HDR : 0;
  const pad = w >= 16 && h >= 16 ? 2 : 1;
  const top = hdr || pad + 1;
  const ix = x + pad + 1, iy = y + top, iw = w - 2 * pad - 2, ih = h - top - pad - 1;
  if (iw < 2 || ih < 2) return;
  const kids = n.ch.filter((c) => c.s > 0);
  if (!kids.length) return;
  n.hdr = hdr;
  n.kids = kids;
  for (const c of kids) { c.w = 0; c.h = 0; }
  squarify(kids, ix, iy, iw, ih, (c, cx, cy, cw, chh) => {
    if (cw >= 0.75 && chh >= 0.75) place(c, cx, cy, cw, chh, depth + 1, list);
  });
}

/* ================================================================ 绘制 */
function snapBox(x, y, w, h) {
  const x0 = Math.round(x), y0 = Math.round(y);
  return [x0, y0, Math.max(1, Math.round(x + w) - x0), Math.max(1, Math.round(y + h) - y0)];
}

const textW = new Map();
function measure(s, font) {
  const key = font + s;
  let w = textW.get(key);
  if (w === undefined) {
    ctx.font = font;
    w = ctx.measureText(s).width;
    if (textW.size > 20000) textW.clear();
    textW.set(key, w);
  }
  return w;
}
function fit(s, font, maxW) {
  if (maxW <= 6) return '';
  if (measure(s, font) <= maxW) return s;
  let lo = 0, hi = s.length;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (measure(s.slice(0, mid) + '…', font) <= maxW) lo = mid; else hi = mid - 1;
  }
  return lo ? s.slice(0, lo) + '…' : '';
}

/** 属于哪个 AI 工具；与所在目录相同时后端省略，沿用上级的。 */
function toolOf(n) {
  for (let m = n; m; m = m.parent) if (m.ag !== undefined) return m.ag;
  return null;
}

const activeHL = () => (S.pinned != null ? S.pinned : S.hl);
function matchesHL(n, hl) {
  if (hl == null) return true;
  if (typeof hl === 'string') return toolOf(n) === +hl.slice(5);
  if (n.t === 'd') return n.c === hl || (hl === RUNNING && n.r > 0);
  return n.c === hl;
}
const FADED = { d: 0.34, f: 0.12, a: 0.22 };
const strength = (n, hl) => (matchesHL(n, hl) ? 1 : FADED[n.t]);

/* 突出显示的切换：每个方框的浓淡从旧状态过渡到新状态 */
const glow = { from: null, to: null, e: 1, stop: null };
function highlight() {
  const next = activeHL();
  if (next === glow.to) return;
  glow.stop?.();
  glow.from = glow.to; glow.to = next; glow.e = 0;
  glow.stop = Motion.run(150, (t) => { glow.e = Motion.ease.out(t); if (!move) render(); });
}
function opacity(n) {
  const to = strength(n, glow.to);
  return glow.e === 1 ? to : strength(n, glow.from) * (1 - glow.e) + to * glow.e;
}

function box(g, x, y, w, h, r) {
  if (r && g.roundRect) {
    g.beginPath();
    g.roundRect(x, y, w, h, r);
    g.fill();
  } else g.fillRect(x, y, w, h);
}

/* 四角星，标出 AI 工具的目录和文件 */
function spark(g, cx, cy, r) {
  g.beginPath();
  g.moveTo(cx, cy - r);
  g.quadraticCurveTo(cx, cy, cx + r, cy);
  g.quadraticCurveTo(cx, cy, cx, cy + r);
  g.quadraticCurveTo(cx, cy, cx - r, cy);
  g.quadraticCurveTo(cx, cy, cx, cy - r);
  g.fill();
}

/**
 * 画一个方框。x, y, w, h 是此刻的位置，alpha 是出现或消失的程度，labels 是文字的浓度；
 * 方框还在移动时不画文字，既看不清又最费时间。
 */
function paintBox(g, n, x, y, w, h, alpha, labels, dpr) {
  const P = PAL.cls[n.c] || PAL.cls[6];
  const soft = w >= 14 && h >= 14;
  if (n.t === 'd') {
    g.globalAlpha = alpha;
    const r = soft ? Math.min(5, w / 6, h / 6) : 0;
    g.fillStyle = P.dirLine;
    box(g, x, y, w, h, r);
    if (w > 2 && h > 2) {
      g.fillStyle = n.hdr ? P.dirHead : n.depth % 2 ? P.dirBg2 : P.dirBg;
      box(g, x + 1, y + 1, w - 2, h - 2, r && r - 1);
      if (n.hdr && h > n.hdr + 3) {
        g.fillStyle = n.depth % 2 ? P.dirBg2 : P.dirBg;
        box(g, x + 1, y + n.hdr, w - 2, h - n.hdr - 1, r && [0, 0, r - 1, r - 1]);
      }
    }
    if (n.hdr && labels) paintHeader(g, n, P, x, y, w, alpha * labels);
    return;
  }
  const gap = w > 3 && h > 3 ? 1 : 0;
  if (n.t === 'f') {
    const v = extVariant(n.n);
    g.globalAlpha = alpha;
    g.fillStyle = P.file[v];
    box(g, x, y, w - gap, h - gap, soft ? 2.5 : 0);
    if (!labels) return;
    g.fillStyle = P.fileText[v];
    if (n.ag !== undefined && w >= 16 && h >= 16) {
      g.globalAlpha = alpha * labels * 0.85;
      spark(g, x + w - 9, y + 8, 4.5);
    }
    if (w < 44 || h < 16) return;
    const twoLines = h >= 34;
    const cy = twoLines ? y + h / 2 - 7 : y + h / 2;
    const room = w - 11 - (n.ag !== undefined ? 8 : 0);
    g.globalAlpha = alpha * labels;
    g.font = PAL.fFile;
    g.fillText(fit(n.n, PAL.fFile, room), x + 5, cy);
    if (twoLines) {
      g.globalAlpha = alpha * labels * 0.78;
      g.font = PAL.fSize;
      g.fillText(fit(fmtBytes(n.s), PAL.fSize, room), x + 5, cy + 15);
    }
    return;
  }
  // 合并的小项目
  g.globalAlpha = alpha;
  g.fillStyle = hatchPattern(g, P, dpr);
  box(g, x, y, w - gap, h - gap, soft ? 2.5 : 0);
  if (labels && w >= 76 && h >= 18) {
    g.globalAlpha = alpha * labels;
    g.fillStyle = P.dirText;
    g.font = PAL.fSize;
    g.fillText(fit(L(`${fmtInt(n.k)} 个小项目`, `${fmtInt(n.k)} small items`), PAL.fSize, w - 10), x + 5, y + Math.min(h / 2, 11));
  }
}

function paintHeader(g, n, P, x, y, w, alpha) {
  let tx = x + 7;
  const cy = y + 1 + (n.hdr - 1) / 2;
  g.globalAlpha = alpha;
  if (n.r) {
    g.fillStyle = PAL.cls[RUNNING].base;
    g.beginPath();
    g.arc(tx + 3, cy, 3.2, 0, Math.PI * 2);
    g.fill();
    tx += 11;
  }
  // 只在一个工具的最上层目录标记，里面的不重复
  if (n.ag !== undefined && toolOf(n.parent) !== n.ag) {
    g.fillStyle = PAL.cls[AGENT].base;
    spark(g, tx + 4, cy, 5.5);
    tx += 13;
  }
  const avail = x + w - 7 - tx;
  const size = fmtBytes(n.s);
  const sw = measure(size, PAL.fSize);
  const name = n.depth === 0 && n.path === S.root ? n.path : n.n;
  const label = fit(name, PAL.fName, avail - (avail > sw + 40 ? sw + 8 : 0));
  g.fillStyle = P.dirText;
  g.font = PAL.fName;
  g.fillText(label, tx, cy);
  const lw = measure(label, PAL.fName);
  if (tx + lw + 8 + sw <= x + w - 7) {
    g.globalAlpha = alpha * 0.66;
    g.font = PAL.fSize;
    g.fillText(size, tx + lw + 8, cy);
  }
}

function setFonts() {
  PAL.fName = `600 11.5px ${PAL.font}`;
  PAL.fSize = `400 11px ${PAL.font}`;
  PAL.fFile = `500 12px ${PAL.font}`;
}

function clearMap() {
  const { W, H, dpr } = S;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.globalAlpha = 1;
  ctx.fillStyle = PAL.mapBg;
  ctx.fillRect(0, 0, W, H);
  ctx.textBaseline = 'middle';
}

function render() {
  clearMap();
  for (const n of S.drawList) paintBox(ctx, n, ...snapBox(n.x, n.y, n.w, n.h), opacity(n), 1, S.dpr);
  ctx.globalAlpha = 1;
  drawOverlay();
}

/* ================================================================ 过渡
   进出文件夹时整个画面像镜头一样推近或拉远：旧布局和新布局按同一个镜头移动，一层溶解成另一层，
   点开的那个方框始终对得上。同一个文件夹的内容变化时（扫描中、刷新后），每个方框按路径找到自己的
   旧位置，从那里长到新位置。 */
let move = null;
const lerp = (a, b, e) => a + (b - a) * e;
const between = (from, to, e) => [lerp(from[0], to[0], e), lerp(from[1], to[1], e), lerp(from[2], to[2], e), lerp(from[3], to[3], e)];
const boxOf = (n) => [n.x, n.y, n.w, n.h];

/** 方框此刻显示的位置，动画中途再次切换时从这里接着走。 */
const shownAt = (n) => (move && n.from ? between(n.from, boxOf(n), move.e) : boxOf(n));

function capture() {
  return { path: S.viewPath, list: S.drawList, at: S.drawList.map(shownAt) };
}

const isInside = (path, folder) => path !== folder && path.startsWith(folder.endsWith(SEP) ? folder : folder + SEP);
/** list 里通向 path 的最深一个方框。 */
function boxToward(list, path) {
  let found = null;
  for (const n of list) if (n.t === 'd' && n.depth > 0 && (n.path === path || isInside(path, n.path))) found = n;
  return found;
}

function stopMove() {
  move?.stop?.();
  move = null;
}

/** 布局已经更新后调用，before 是更新前用 capture() 记下的画面。 */
function transition(before, live) {
  stopMove();
  if (!Motion.enabled || !S.drawList.length) { render(); return; }
  const { W, H } = S;
  // 镜头对准画面里的一块 r：zoom 把它放大到整个视口，unzoom 相反
  const zoom = (r) => ([x, y, w, h]) => [(x - r[0]) * W / r[2], (y - r[1]) * H / r[3], w * W / r[2], h * H / r[3]];
  const unzoom = (r) => ([x, y, w, h]) => [r[0] + x * r[2] / W, r[1] + y * r[3] / H, w * r[2] / W, h * r[3] / H];
  const big = (r) => r[2] >= 3 && r[3] >= 3;
  const layer = (list, from, to) => list.map((n, i) => ({ n, from: from(i), to: to(i) }));
  let frame, ms = 420;

  const entered = before.path && isInside(S.viewPath, before.path) ? boxToward(before.list, S.viewPath) : null;
  const left = before.path && isInside(before.path, S.viewPath) ? boxToward(S.drawList, before.path) : null;
  if (entered && big(before.at[before.list.indexOf(entered)])) {
    const r = before.at[before.list.indexOf(entered)];
    const old = layer(before.list, (i) => before.at[i], (i) => zoom(r)(before.at[i]));
    const next = layer(S.drawList, (i) => unzoom(r)(boxOf(S.drawList[i])), (i) => boxOf(S.drawList[i]));
    frame = (t, e) => {
      const solid = Math.min(1, e / 0.6);
      for (const item of old) if (solid < 1 || !isInside(item.n.path, entered.path)) paintMoving(item, e, 1, 0);
      for (const item of next) paintMoving(item, e, solid, settled(t));
    };
  } else if (left && big(boxOf(left))) {
    const r = boxOf(left);
    const next = layer(S.drawList, (i) => zoom(r)(boxOf(S.drawList[i])), (i) => boxOf(S.drawList[i]));
    const old = layer(before.list, (i) => before.at[i], (i) => unzoom(r)(before.at[i]));
    frame = (t, e) => {
      const fading = 1 - Math.min(1, e / 0.75);
      for (const item of next) paintMoving(item, e, 1, settled(t));
      if (fading > 0) for (const item of old) paintMoving(item, e, fading, 0);
    };
  } else if (before.list.length && before.path === S.viewPath) {
    ms = live ? 700 : 420;
    const known = new Map(before.list.map((n, i) => [n.path, before.at[i]]));
    for (const n of S.drawList) {
      n.from = known.get(n.path) || [n.x + n.w * 0.2, n.y + n.h * 0.2, n.w * 0.6, n.h * 0.6];
      n.born = !known.has(n.path);
    }
    frame = (t, e) => {
      for (const n of S.drawList) paintMoving({ n, from: n.from, to: boxOf(n) }, e, n.born ? e : 1, settled(t));
    };
  } else {
    // 第一次显示，或跳到不相干的位置：从外到内一层层出现
    ms = 640;
    frame = (t) => {
      for (const n of S.drawList) {
        const own = Motion.ease.out(Math.min(1, Math.max(0, (t - Math.min(n.depth, 6) * 0.075) / 0.5)));
        const inset = (1 - own) * 0.07;
        if (own > 0) paintMoving({ n, from: [n.x + n.w * inset, n.y + n.h * inset, n.w * (1 - inset * 2), n.h * (1 - inset * 2)], to: null }, 0, own, settled(t));
      }
    };
  }
  // 镜头推拉时画面和最终位置对不上，这段时间不响应点击，免得点到别的东西
  const current = { e: 0, stop: null, camera: !!(entered || left) };
  move = current;
  drawOverlay();
  current.stop = Motion.run(ms, (t) => {
    current.e = Motion.ease.out(t);
    clearMap();
    frame(t, current.e);
    ctx.globalAlpha = 1;
  }, () => {
    if (move !== current) return;
    move = null;
    for (const n of S.drawList) n.from = null;
    render();
  });
}

/** 走到最后一段，位置基本不动了，文字再淡入。 */
const settled = (t) => Math.max(0, (t - 0.62) / 0.38);

function paintMoving({ n, from, to }, e, alpha, labels) {
  const [x, y, w, h] = to ? between(from, to, e) : from;
  if (w < 1.5 || h < 1.5 || x > S.W || y > S.H || x + w < 0 || y + h < 0) return;
  paintBox(ctx, n, ...snapBox(x, y, w, h), alpha * opacity(n), labels, S.dpr);
}

/* 还没有任何结果时的占位画面：一组空方框，光带扫过 */
const waiting = { list: null, W: 0, H: 0, id: 0 };
function showWaiting(on) {
  if (!on) { cancelAnimationFrame(waiting.id); waiting.id = 0; return; }
  if (waiting.id) return;
  const paint = (now) => {
    const { W, H } = S;
    if (!waiting.list || waiting.W !== W || waiting.H !== H) {
      let seed = 7;
      const random = () => { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };
      const make = (depth) => {
        const kids = depth ? Array.from({ length: 4 + Math.floor(random() * 4) }, () => make(depth - 1)) : null;
        return { t: depth ? 'd' : 'f', s: 1 + random() ** 3 * 14, c: 6, n: '', ch: kids?.sort((a, b) => b.s - a.s) };
      };
      Object.assign(waiting, { list: arrange(make(2), W, H).filter((n) => n.t === 'f'), W, H });
    }
    clearMap();
    const sweep = Motion.enabled ? ((now / 1500) % 1.6) * (W + H) - 0.3 * (W + H) : -1e4;
    for (const n of waiting.list) {
      const distance = Math.abs(n.x + n.w / 2 + n.y + n.h / 2 - sweep) / (0.22 * (W + H));
      ctx.globalAlpha = 0.06 + 0.12 * Math.max(0, 1 - distance);
      ctx.fillStyle = PAL.text;
      box(ctx, n.x, n.y, n.w - 3, n.h - 3, Math.min(5, n.w / 5, n.h / 5));
    }
    ctx.globalAlpha = 1;
    waiting.id = Motion.enabled ? requestAnimationFrame(paint) : 0;
  };
  waiting.id = requestAnimationFrame(paint);
}

/* ================================================================ 悬停、选中 */
/* 悬停框从上一个方框滑到下一个，眼睛更容易跟上 */
const pointer = { at: null, stop: null };
const flash = { node: null, t: 1, stop: null };

function strokeBox([bx, by, bw, bh], color, width, halo) {
  const [x, y, w, h] = snapBox(bx, by, bw, bh);
  const outline = (inset, size) => {
    octx.lineWidth = size;
    octx.beginPath();
    const r = w >= 14 && h >= 14 ? 4 : 0;
    if (octx.roundRect) octx.roundRect(x + inset, y + inset, Math.max(0, w - inset * 2), Math.max(0, h - inset * 2), r);
    else octx.rect(x + inset, y + inset, w - inset * 2, h - inset * 2);
    octx.stroke();
  };
  if (halo) { octx.strokeStyle = halo; outline(width / 2, width + 2); }
  octx.strokeStyle = color;
  outline(width / 2, width);
}
const visible = (n) => n && n.w > 0 && n.layoutVersion === layoutVersion;

function drawOverlay() {
  const { W, H, dpr } = S;
  octx.setTransform(dpr, 0, 0, dpr, 0, 0);
  octx.clearRect(0, 0, W, H);
  if (move) return;      // 方框还在移动，框线会对不上
  const hv = S.hover, at = boxOf;
  if (visible(hv) && hv.parent && hv.t !== 'd') strokeBox(at(hv.parent), PAL.hoverParent, 1);
  if (visible(S.selected)) strokeBox(at(S.selected), PAL.sel, 2, PAL.selHalo);
  if (visible(hv) && hv !== S.selected) strokeBox(pointer.at || at(hv), PAL.hover, 1.5);
  if (flash.t < 1 && visible(flash.node)) {
    const [x, y, w, h] = at(flash.node);
    for (const start of [0, 0.35]) {
      const t = (flash.t - start) / 0.65;
      if (t <= 0 || t >= 1) continue;
      const grow = Motion.ease.out(t) * 14;
      octx.globalAlpha = (1 - t) * 0.9;
      strokeBox([x - grow, y - grow, w + grow * 2, h + grow * 2], PAL.sel, 2);
      octx.globalAlpha = 1;
    }
  }
}

function setHover(n) {
  if (n === S.hover) return;
  const from = pointer.at || (visible(S.hover) ? boxOf(S.hover) : null);
  S.hover = n;
  overlay.style.cursor = n && n.t === 'd' && n !== S.tree ? 'zoom-in' : 'default';
  pointer.stop?.();
  pointer.at = null;
  if (!n || !from || move) { drawOverlay(); return; }
  pointer.stop = Motion.run(110, (t) => {
    pointer.at = t < 1 ? between(from, boxOf(n), Motion.ease.out(t)) : null;
    drawOverlay();
  });
}

/** 用扩散的框线指出一个方框，用于搜索、最大文件和 AI 助手的定位。 */
function pointOut(n) {
  if (!n) return;
  flash.stop?.();
  flash.node = n;
  flash.stop = Motion.run(1100, (t) => { flash.t = t; drawOverlay(); });
}

function hit(x, y) {
  let n = S.tree;
  const inside = (m) => m.w > 0 && x >= m.x && x < m.x + m.w && y >= m.y && y < m.y + m.h;
  if (!n || !inside(n)) return null;
  outer: while (n.kids) {
    for (const c of n.kids) {
      if (inside(c)) { n = c; continue outer; }
    }
    break;
  }
  return n;
}

function findByPath(path) {
  if (!path) return null;
  for (const n of S.drawList) if (n.path === path) return n;
  return null;
}

/* ================================================================ 尺寸 */
function resize() {
  const r = $('mapwrap').getBoundingClientRect();
  S.dpr = window.devicePixelRatio || 1;
  S.W = Math.max(1, Math.floor(r.width));
  S.H = Math.max(1, Math.floor(r.height));
  for (const c of [map, overlay]) {
    c.width = Math.round(S.W * S.dpr);
    c.height = Math.round(S.H * S.dpr);
  }
  repaint();
}

/** 尺寸或颜色变化后立即重画，不做过渡。 */
function repaint() {
  for (const P of PAL.cls) P.pat = null;
  stopMove();
  layout();
  render();
  if (S.selectedPath) S.selected = findByPath(S.selectedPath) || S.selected;
}

/* ================================================================ 视图切换 */
let busyTimer = 0;
async function loadView(path, opts = {}) {
  if (!S.fullIndex) return loadTree(path, opts);
  if (opts.live) return S.navigation ? false : loadTree(path, opts);
  S.visits += 1;
  const navigation = {};
  S.navigation = navigation;
  try {
    return await loadTree(path, opts);
  } finally {
    if (S.navigation === navigation) S.navigation = null;
  }
}

async function loadTree(path, opts) {
  const seq = ++S.fetchSeq;
  const frac = Math.min(0.01, Math.max(1e-6, MIN_PX_AREA / (S.W * S.H)));
  if (!opts.live) {
    clearTimeout(busyTimer);
    busyTimer = setTimeout(() => { $('busy').textContent = L('正在加载…', 'Loading…'); $('busy').hidden = false; }, 350);
  }
  let data;
  try {
    data = await api(`/api/tree?path=${encodeURIComponent(path)}&frac=${frac}`);
  } catch (e) {
    if (!opts.live) toast(e.message);
    return false;
  } finally {
    if (!opts.live) { clearTimeout(busyTimer); $('busy').hidden = true; }
  }
  if (seq !== S.fetchSeq) return false;

  const view = S.fullIndex ? { path, frac, size: data.tree.s, threshold: Math.max(1, Math.floor(data.tree.s * frac)) } : null;
  applyTree(data, view, opts.live);
  if (S.fullIndex) {
    refreshLargest(data.state, opts.live);
    refreshAgents(data.state, opts.live);
    if (opts.selectFile) selectIndexedFile(opts.selectFile);
    else if (opts.selectRoot) select(S.tree);
  }
  return true;
}

function applyTree(data, view, live) {
  const viewChanged = data.path !== S.viewPath;
  const clearGroup = viewChanged && S.fullIndex && S.selected?.t === 'a';
  if (viewChanged && S.fullIndex) {
    S.largest = null;
    S.largestRequest = null;
  }
  const before = capture();
  showWaiting(false);
  S.root = data.root;
  S.viewPath = data.path;
  S.totals = data.totals;
  prep(data.tree, null, data.path, view);
  S.tree = data.tree;
  layout();
  if (clearGroup) select(null);
  else S.selected = findByPath(S.selectedPath) || (S.selected && S.selected.path === S.selectedPath ? S.selected : null);
  pointer.stop?.();
  pointer.at = null;
  S.hover = S.mouse ? hit(S.mouse.x, S.mouse.y) : null;
  if (data.tree.s > 0) transition(before, live);
  else { stopMove(); render(); showWaiting(data.state === 'scanning'); }
  renderCrumbs();
  renderLegend();
  renderTop();
  if (S.tooltipShown && S.hover) showTooltip(S.hover, S.mouse.cx, S.mouse.cy);
  if (viewChanged) {
    const u = new URL(location.href);
    u.searchParams.set('view', data.path);
    history.replaceState(null, '', u);
    reportUiState();
  }
}

function enter(n) {
  if (!n) return;
  if (n.t !== 'd') n = n.parent;
  if (!n || n === S.tree) return;
  loadView(n.path);
}

function goUp() {
  if (!S.viewPath || !S.root || S.viewPath === S.root) return;
  loadView(parentPath(S.viewPath));
}

/* ================================================================ 面板 */
function renderCrumbs() {
  const el = $('crumbs');
  el.innerHTML = '';
  if (!S.root || !S.viewPath) { $('viewSize').textContent = ''; $('upBtn').disabled = true; return; }
  const parts = [{ label: S.root, path: S.root }];
  if (S.viewPath !== S.root) {
    const rel = S.viewPath.slice(S.root.endsWith(SEP) ? S.root.length : S.root.length + 1).split(SEP);
    let p = S.root;
    for (const r of rel) { p = joinPath(p, r); parts.push({ label: r, path: p }); }
  }
  parts.forEach((pt, i) => {
    if (i) {
      const s = document.createElement('span');
      s.className = 'sep';
      s.textContent = '›';
      el.appendChild(s);
    }
    const b = document.createElement('button');
    b.textContent = pt.label;
    b.title = pt.path;
    b.onclick = () => { if (pt.path !== S.viewPath) loadView(pt.path); };
    el.appendChild(b);
  });
  el.scrollLeft = el.scrollWidth;
  $('upBtn').disabled = S.viewPath === S.root;
  const t = S.tree;
  $('viewSize').innerHTML = t
    ? L(`<span>${fmtInt(t.nf)} 个文件</span><span>${fmtInt(t.nd)} 个文件夹</span><b>${fmtBytes(t.s)}</b>`,
      `<span>${fmtInt(t.nf)} ${pl(t.nf, 'file')}</span><span>${fmtInt(t.nd)} ${pl(t.nd, 'folder')}</span><b>${fmtBytes(t.s)}</b>`)
    : '';
}

function isReadingMft() {
  return S.status != null && S.status.state === 'scanning' && S.status.mft_records != null;
}

/* 图例的行只在类别或语言变化时重建，数值变化时原地更新，长条和数字才能平滑过渡 */
function renderLegend() {
  const ul = $('legend'), mix = $('mix');
  const classes = S.meta ? S.meta.classes : [];
  const order = LEGEND_ORDER.filter((id) => classes[id]);
  const key = LANG + order.join();
  if (ul.dataset.key !== key) {
    ul.dataset.key = key;
    ul.innerHTML = order.map((id) => `<li data-c="${id}" title="${esc(classes[id].desc)}">
      <span class="sw" style="background:${clsVar(id)}"></span><span class="lb">${esc(classes[id].label)}</span>
      <span class="sz"></span><span class="pc"></span></li>`).join('');
    mix.innerHTML = order.map((id) => `<i data-c="${id}" style="background:${clsVar(id)}"></i>`).join('');
  }
  const reading = isReadingMft();
  const tot = S.totals || [];
  const size = (id) => Math.max(0, tot[id] || 0);
  const sum = order.reduce((all, id) => all + size(id), 0);
  for (const id of order) {
    const row = ul.querySelector(`[data-c="${id}"]`);
    if (reading) row.querySelector('.sz').textContent = '—';
    else Motion.count(row.querySelector('.sz'), size(id), fmtBytes);
    row.querySelector('.pc').textContent = reading ? '' : pct(size(id), sum);
    mix.querySelector(`[data-c="${id}"]`).style.width = `${!reading && sum ? (size(id) / sum) * 100 : 0}%`;
  }
  renderLegendClasses();
}

function renderLegendClasses() {
  const hl = activeHL();
  const dimmed = (c) => typeof hl === 'number' && hl !== c;
  for (const el of $('legend').children) {
    const c = +el.dataset.c;
    el.classList.toggle('active', S.pinned === c);
    el.classList.toggle('dimmed', dimmed(c));
  }
  for (const el of $('mix').children) el.classList.toggle('dimmed', dimmed(+el.dataset.c));
}

function refreshLargest(state, live) {
  if (state === 'scanning' && isReadingMft()) return;
  const path = S.viewPath;
  const started = performance.now();
  const previous = S.largestRequest;
  if (live && state === 'scanning' && previous && previous.path === path && previous.state === state
      && (previous.pending || started - previous.started < 1200)) return;

  const request = { path, state, started, pending: true, failed: false };
  S.largestRequest = request;
  if (S.largest === null) renderTop();
  api(`/api/largest?path=${encodeURIComponent(path)}`).then(({ files }) => {
    if (S.largestRequest === request) S.largest = files.map(indexedFile);
  }).catch(() => {
    request.failed = true;
  }).finally(() => {
    request.pending = false;
    if (S.largestRequest === request) renderTop();
  });
}

/* ---- AI 助手留下的文件：按工具汇总，展开看各种用途 ---- */
function refreshAgents(state, live) {
  if (!S.meta?.agents || (state === 'scanning' && isReadingMft())) return;
  const path = S.viewPath;
  const started = performance.now();
  const previous = S.agentsRequest;
  if (live && state === 'scanning' && previous?.path === path && (previous.pending || started - previous.started < 1200)) return;
  const request = { path, started, pending: true };
  S.agentsRequest = request;
  api(`/api/agents?path=${encodeURIComponent(path)}`).then((data) => {
    if (S.agentsRequest === request) { S.agents = data; renderAgents(); }
  }).catch(() => {
    if (S.agentsRequest === request) { S.agents = null; renderAgents(); }
  }).finally(() => { request.pending = false; });
}

function renderAgents() {
  const panel = $('agentsPanel'), ul = $('agents'), data = S.agents;
  const tools = data ? data.tools.filter((tool) => tool.bytes > 0) : [];
  panel.hidden = !tools.length;
  if (!tools.length) { ul.innerHTML = ''; return; }
  Motion.count($('agentsTotal'), data.bytes, fmtBytes);
  const shown = S.allTools ? tools : tools.slice(0, 4);
  const most = tools[0].bytes;
  const index = (key) => S.meta.agents.findIndex((agent) => agent.key === key);
  ul.innerHTML = shown.map((tool) => {
    const open = S.openTool === tool.agent;
    const share = (bytes) => `${(bytes / most) * 100}%`;
    return `<li data-tool="${index(tool.agent)}">
      <button type="button" class="agent-row" data-key="${esc(tool.agent)}" aria-expanded="${open}">
        <span class="nm">${esc(tool.name)}${tool.retired ? `<span class="retired">${L('已停止服务', 'discontinued')}</span>` : ''}</span>
        <span class="sz">${fmtBytes(tool.bytes)}</span>
        <svg class="chev" viewBox="0 0 12 12" width="12" height="12" aria-hidden="true"><path d="M4.5 2.5 8 6l-3.5 3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>
        <span class="bar"><i style="width:${share(tool.bytes - tool.cleanable_bytes)};background:${clsVar(AGENT)}"></i><i style="width:${share(tool.cleanable_bytes)};background:${clsVar(CACHE)}"></i></span>
      </button>
      <div class="agent-parts${open ? ' open' : ''}"><ul>${tool.parts.filter((part) => part.bytes > 0).map((part) => `<li>
        <button type="button" class="agent-part" data-path="${esc(part.path || '')}" title="${esc(part.path || '')}\n${esc(part.advice)}">
          <span class="dot" style="background:${clsVar(CLASS_KEYS.indexOf(part.category))}"></span>
          <span>${esc(part.label)}${part.safety === 'safe_to_clean' ? ` <span class="safe">${L('可清理', 'cleanable')}</span>` : ''}</span>
          <span class="sz">${fmtBytes(part.bytes)}</span>
        </button></li>`).join('')}</ul></div>
    </li>`;
  }).join('');
  const cleanable = tools.reduce((all, tool) => all + tool.cleanable_bytes, 0);
  if (cleanable > 0) {
    ul.insertAdjacentHTML('beforeend', `<li class="agents-note">${L(
      `其中 ${fmtBytes(cleanable)} 是缓存和临时文件，通常可以清理。会话记录删掉就找不回来了。`,
      `${fmtBytes(cleanable)} of this is caches and temporary files, usually safe to clean. Conversations cannot be recovered once deleted.`)}</li>`);
  }
  const more = $('agentsMore');
  more.hidden = tools.length <= 4;
  more.textContent = S.allTools ? L('收起', 'Show fewer') : L(`显示全部 ${tools.length} 个`, `Show all ${tools.length}`);
}

function bindAgents() {
  const ul = $('agents');
  ul.addEventListener('click', (e) => {
    const part = e.target.closest('.agent-part');
    if (part) { if (part.dataset.path) showPath(part.dataset.path); return; }
    const row = e.target.closest('.agent-row');
    if (!row) return;
    const open = S.openTool !== row.dataset.key;
    S.openTool = open ? row.dataset.key : null;
    for (const other of ul.querySelectorAll('.agent-row')) {
      const mine = open && other === row;
      other.setAttribute('aria-expanded', mine);
      other.nextElementSibling.classList.toggle('open', mine);
    }
  });
  ul.addEventListener('mouseover', (e) => {
    const li = e.target.closest('li[data-tool]');
    S.hl = li ? `tool:${li.dataset.tool}` : null;
    highlight();
  });
  ul.addEventListener('mouseleave', () => { S.hl = null; highlight(); });
  $('agentsMore').onclick = () => { S.allTools = !S.allTools; renderAgents(); };
}

/** 跳到某个文件或文件夹：在上级里显示它，能看出和周围的大小对比；太小看不清时直接进入。 */
async function showPath(path) {
  const visits = S.visits;
  let info;
  try {
    info = await api(`/api/info?path=${encodeURIComponent(path)}`);
  } catch (e) { toast(e.message); return null; }
  if (S.visits !== visits) return null;   // 等待时用户已经去了别处，不把他拉回来
  $('welcome').hidden = true;
  const target = info.path;
  const isRoot = target === S.root;
  const parent = isRoot ? target : parentPath(target);
  if (S.viewPath !== parent && !await loadView(parent)) return null;
  let n = findByPath(target);
  if ((!n || !(n.w > 4 && n.h > 4)) && info.type === 'dir' && !isRoot) {
    if (!await loadView(target)) return null;
    n = S.tree;
  }
  if (n) {
    select(n);
    pointOut(n);
  }
  return target;
}

function renderTop() {
  if (isReadingMft()) {
    $('topFiles').innerHTML = `<li class="empty">${L('读完后显示', 'Shown when reading finishes')}</li>`;
    return;
  }
  let top;
  if (S.fullIndex) {
    top = S.largest || [];
  } else {
    const files = [];
    const stack = S.tree ? [S.tree] : [];
    while (stack.length) {
      const n = stack.pop();
      if (n.t === 'f') files.push(n);
      else if (n.ch) for (const c of n.ch) stack.push(c);
    }
    files.sort((a, b) => b.s - a.s);
    top = files.slice(0, 10);
  }
  const ol = $('topFiles');
  if (!top.length) {
    let message = L('暂无', 'None');
    if (S.fullIndex && S.largestRequest && S.largest === null) {
      if (S.largestRequest.pending) message = L('正在加载…', 'Loading…');
      else if (S.largestRequest.failed) message = L('无法读取最大文件', 'Could not load the largest files');
    }
    ol.innerHTML = `<li class="empty">${message}</li>`;
    return;
  }
  ol.innerHTML = top.map((f, i) => `<li data-i="${i}" title="${esc(f.path)}">
      <span class="dot" style="background:${clsVar(f.c)}"></span>
      <span class="nm">${esc(f.n)}</span><span class="sz">${fmtBytes(f.s)}</span></li>`).join('');
  ol.querySelectorAll('li').forEach((li) => {
    const f = top[+li.dataset.i];
    li.onclick = S.fullIndex ? () => selectIndexedFile(f)
      : () => { select(f); pointOut(f); };
  });
}

function clsLabel(id) { return S.meta ? S.meta.classes[id].label : ''; }

const WARN = {
  0: ['系统核心文件：删除或修改可能导致系统无法启动。', 'System core file: deleting or changing it can stop the system from booting.'],
  1: ['正被程序使用：如需删除，请先关闭相关程序。', 'In use by a program: close that program before deleting it.'],
  2: null,   // 见 OS_TEXT.system
  3: ['配置文件：删除会丢失相应程序的设置。', 'Settings file: deleting it loses that program\'s settings.'],
  5: ['缓存/临时文件：一般可以清理，程序会按需重新生成。', 'Cache / temporary file: usually safe to clean; programs recreate it when needed.'],
  7: ['AI 助手留下的数据：不影响系统，但可能包含对话历史、记忆或没提交的改动，确认不需要再删。',
    'Left by an AI agent: the system does not need it, but it can hold chat history, memory or uncommitted work. Delete only what you no longer need.'],
};
const warnText = (c) => (c === 2 ? osText().system : WARN[c] ? L(WARN[c][0], WARN[c][1]) : '');

function uninstallHint(pkg) {
  const m = S.status && S.status.pkg && S.status.pkg.manager;
  if (!pkg || !['pacman', 'dpkg', 'rpm'].includes(m)) return '';
  const cmd = m === 'pacman' ? `sudo pacman -Rs ${pkg}` : m === 'dpkg' ? `sudo apt remove ${pkg}` : `sudo dnf remove ${pkg}`;
  return `<br>${L('卸载命令：', 'Uninstall command: ')}<code>${esc(cmd)}</code>`;
}

const detailPlaceholder = () => `<p class="muted">${L('点击方框查看详情，双击进入文件夹。',
  'Click a box to see details; double-click to open a folder.')}</p>`;

async function select(n) {
  const selection = S.fullIndex ? (select.seq = (select.seq || 0) + 1) : null;
  S.selected = n;
  S.selectedPath = n ? n.path : null;
  drawOverlay();
  reportUiState();
  const box = $('detail');
  if (!n) {
    box.innerHTML = detailPlaceholder();
    return;
  }
  if (n.t === 'a') {
    const summary = `<div class="d-name">${L(`${fmtInt(n.k)} 个较小的项目`, `${fmtInt(n.k)} smaller items`)}</div>
      <div class="d-path">${esc(n.parent ? n.parent.path : '')}</div>
      <dl><dt>${L('合计大小', 'Total size')}</dt><dd>${fmtBytes(n.s)}</dd><dt>${L('主要类别', 'Main category')}</dt><dd>${esc(clsLabel(n.c))}</dd></dl>`;
    if (S.fullIndex) {
      box.innerHTML = `${summary}
        <p id="groupStatus" class="why" role="status"></p>
        <ul id="groupItems" class="indexed-list group-items"></ul>
        <button id="groupMore" class="btn small group-more" type="button" hidden>${L('显示更多', 'Show more')}</button>`;
      loadGroup(n, selection);
      return;
    }
    box.innerHTML = `${summary}
      <p class="why">${L('这些项目太小，在当前缩放下合并成一个方框显示。进入所在文件夹即可看到它们。',
        'These items are too small to show at this size, so they are drawn as one box. Open their folder to see them.')}</p>
      ${n.parent && n.parent !== S.tree ? `<div class="actions"><button class="btn small" id="aEnter">${L('进入所在文件夹', 'Open folder')}</button></div>` : ''}`;
    const b = $('aEnter');
    if (b) b.onclick = () => enter(n.parent);
    return;
  }
  const seq = selection ?? (select.seq = (select.seq || 0) + 1);
  renderDetail(n, null);
  try {
    const info = await api(`/api/info?path=${encodeURIComponent(n.path)}`);
    if (seq === select.seq) renderDetail(n, info);
  } catch (e) { /* 扫描中可能暂时找不到，保留本地信息 */ }
}

function renderDetail(n, info) {
  const c = info ? info.cls : n.c;
  const isDir = n.t === 'd';
  const parentSize = n.parent ? n.parent.s : n.s;
  const rows = [];
  if (info && info.kind) rows.push([L('类型', 'Type'), esc(info.kind)]);
  const flen = info && info.apparent != null && Math.abs(info.apparent - n.s) > 4096
    ? L(`（文件长度 ${fmtBytes(info.apparent)}）`, ` (file length ${fmtBytes(info.apparent)})`) : '';
  rows.push([L('大小', 'Size'), `${fmtBytes(n.s)}${flen}`]);
  if (n.parent) rows.push([L('占上级', 'Share of parent'), pct(n.s, parentSize)]);
  if (S.tree && n !== S.tree) rows.push([L('占当前视图', 'Share of view'), pct(n.s, S.tree.s)]);
  if (isDir) {
    rows.push([L('包含', 'Contains'), L(`${fmtInt(n.nf)} 个文件，${fmtInt(n.nd)} 个文件夹`,
      `${fmtInt(n.nf)} ${pl(n.nf, 'file')}, ${fmtInt(n.nd)} ${pl(n.nd, 'folder')}`)]);
  }
  if (info && info.mtime) rows.push([L('修改时间', 'Modified'), info.mtime]);
  if (info && info.mode) rows.push([L('权限', 'Permissions'), info.owner ? `${info.mode} ${esc(info.owner)}:${esc(info.group)}` : info.mode]);
  if (info && info.agent) rows.push([L('AI 工具', 'AI tool'), `${esc(info.agent.name)}${info.agent.retired ? L('（已停止服务）', ' (discontinued)') : ''}`]);
  else if (info && info.app) rows.push([L('所属程序', 'App'), esc(info.app)]);
  const pkg = (info && info.pkg) || n.pk;
  if (pkg) rows.push([L('软件包', 'Package'), esc(pkg)]);
  if (info && info.mount) {
    rows.push([L('分区', 'Partition'), L(`${esc(info.mount.source)}（${esc(info.mount.fstype)}）`,
      `${esc(info.mount.source)} (${esc(info.mount.fstype)})`)]);
  }

  const badge = (id) => `<span class="badge"><span class="dot" style="background:${clsVar(id)}"></span>${esc(clsLabel(id))}</span>`;
  let badges = badge(c);
  const sc = info ? info.static_cls : n.sc;
  if (c === RUNNING && sc != null && sc !== RUNNING) {
    badges += badge(sc);
  }

  let procs = '';
  if (info && info.procs && info.procs.length) {
    procs = `<div class="procs">${info.procs.map((p) => `<div><span>${esc(p.comm)} <span class="pk">PID ${p.pid || '—'}</span></span><span class="pk">${esc(p.kind)}</span></div>`).join('')}
      ${info.nprocs > info.procs.length ? `<div class="pk">${L(`…共 ${info.nprocs} 个进程`, `…${info.nprocs} processes in total`)}</div>` : ''}</div>`;
  } else if (!info && n.p) {
    procs = `<div class="procs"><div>${esc(n.p)}</div></div>`;
  }
  let running = '';
  const rc = info ? info.running : n.r;
  if (isDir && rc) {
    running = `<p class="why"><span class="dot" style="background:${clsVar(RUNNING)}"></span> ${L(`其中有 ${fmtInt(rc)} 个文件正被运行中的程序使用`,
      `${fmtInt(rc)} ${pl(rc, 'file')} inside ${rc === 1 ? 'is' : 'are'} in use by running programs`)}</p>`;
  }

  const warnCls = c === RUNNING ? RUNNING : (sc != null ? sc : c);
  let warn = warnText(c) || warnText(warnCls);
  if (warn && (c === 2 || sc === 2) && pkg && !isDir) warn += uninstallHint(pkg);
  if (isDir && !info && warnCls === CACHE) {
    warn = '';   // 要等后端确认里面只有缓存，不能先说可以清理
  } else if (info && info.kept != null) {
    const kept = fmtBytes(info.kept);
    const what = info.kept > 0
      ? L(`有 ${kept} 不是缓存（例如下载的模型、设置或个人文件）`, `${kept} inside this cache folder is not cache (downloaded models, settings or personal files, for example).`)
      : L('有不属于缓存的小文件（例如登录凭据）或读不到的内容', 'This cache folder also holds small files that are not cache, such as credentials, or content that could not be read.');
    warn = L(`这个缓存文件夹里${what}。不要整个删除，进去只清理绿色的部分。`,
      `${what} Do not delete it as a whole: open it and clean only the green parts.`);
  }
  if (info && info.denied) {
    warn = L(`没有权限读取此文件夹的内容，大小未计入。${osText().elevate}。`,
      `No permission to read this folder; its size is not counted. ${cap(osText().elevate)}.`);
  }
  const warnHtml = warn
    ? `<div class="warn" style="--c:${clsVar(warnCls)}"><span class="dot" style="background:${clsVar(warnCls)}"></span><div>${warn}</div></div>`
    : '';

  const canEnter = isDir && n !== S.tree;
  const parentAction = S.fullIndex && n.folder
    ? `<button class="btn small" data-act="parent">${L('进入所在文件夹', 'Open containing folder')}</button>\n      ` : '';
  $('detail').innerHTML = `
    <div class="d-name">${esc(n.depth === 0 && n.path === S.root ? n.path : n.n)}</div>
    <div class="d-path">${esc(n.path)}</div>
    <div class="badges">${badges}</div>
    ${info && info.reason ? `<p class="why">${esc(info.reason)}</p>` : '<p class="why">&nbsp;</p>'}
    <dl>${rows.map(([k, v]) => `<dt>${k}</dt><dd>${v}</dd>`).join('')}</dl>
    ${running}${procs}${warnHtml}
    ${info && info.gone ? `<p class="why">⚠ ${L('该项目在扫描后已被删除或移动。', 'This item was deleted or moved after the scan.')}</p>` : ''}
    <div class="actions">
      ${canEnter ? `<button class="btn small" data-act="enter">${L('进入', 'Open')}</button>` : ''}
      ${parentAction}<button class="btn small" data-act="reveal">${L('在文件管理器中显示', 'Show in file manager')}</button>
      <button class="btn small" data-act="copy">${L('复制路径', 'Copy path')}</button>
    </div>`;
  $('detail').querySelectorAll('[data-act]').forEach((b) => {
    b.onclick = () => {
      const act = b.dataset.act;
      if (act === 'enter') enter(n);
      else if (act === 'parent') openContainingFolder(n);
      else if (act === 'reveal') api('/api/reveal', { path: n.path }).then(() => toast(L('已在文件管理器中打开', 'Opened in the file manager'))).catch((e) => toast(e.message));
      else if (act === 'copy') copyText(n.path);
    };
  });
}

/* ================================================================ 完整索引 */
function indexedFile(item) {
  return { t: 'f', n: item.name, s: item.size, c: item.cls, path: item.path, folder: item.parent };
}

function selectIndexedFile(file) {
  const drawn = findByPath(file.path);
  select(drawn || file);
  if (drawn) pointOut(drawn);
}

function openContainingFolder(file) {
  if (file.folder === S.viewPath) selectIndexedFile(file);
  else return loadView(file.folder, { selectFile: file });
}

function openIndexedItem(item) {
  if (item.type === 'dir') {
    if (item.path === S.viewPath) select(S.tree);
    else return loadView(item.path, { selectRoot: true });
  } else {
    return openContainingFolder(indexedFile(item));
  }
}

function indexRows(items, offset = 0, showParent = false) {
  return items.map((item, i) => `<li>
    <button type="button" class="indexed-row" data-i="${offset + i}" title="${esc(item.path)}">
      <span class="indexed-name">${esc(item.name)}</span><span class="indexed-size">${fmtBytes(item.size)}</span>
      <span class="indexed-cls"><span class="dot" style="background:${clsVar(item.cls)}"></span>${esc(clsLabel(item.cls))}${item.type === 'dir' ? ` · ${L('文件夹', 'Folder')}` : ''}</span>
      ${showParent ? `<span class="indexed-parent"><bdi>${esc(item.parent)}</bdi></span>` : ''}
    </button>
  </li>`).join('');
}

function loadGroup(node, selection) {
  const status = $('groupStatus'), list = $('groupItems'), more = $('groupMore');
  const { view, ordinal } = node.group;
  const params = new URLSearchParams({
    path: view.path, parent: node.parent.path, frac: view.frac, group: ordinal,
    view_size: view.size, parent_files: node.parent.nf, parent_dirs: node.parent.nd,
    size: node.s, count: node.k, cls: node.c,
  });
  const items = [];
  list.onclick = (e) => {
    const row = e.target.closest('button[data-i]');
    if (!row) return;
    const item = items[+row.dataset.i];
    if (item.type === 'dir') openIndexedItem(item);
    else selectIndexedFile(indexedFile(item));
  };
  status.textContent = L('正在加载…', 'Loading…');
  async function loadPage(offset) {
    const moveFocus = document.activeElement === more;
    more.disabled = true;
    params.set('offset', offset);
    try {
      const page = await api(`/api/aggregate?${params}`);
      if (selection !== select.seq) return;
      items.push(...page.items);
      list.insertAdjacentHTML('beforeend', indexRows(page.items, offset));
      status.textContent = page.kind === 'rest'
        ? L('超过每个文件夹显示上限的文件', 'Files beyond the per-folder display limit')
        : L('当前缩放下合并显示的项目', 'Items grouped at this zoom level');
      more.hidden = page.next_offset === null;
      more.onclick = () => loadPage(page.next_offset);
      if (moveFocus) list.querySelector(`[data-i="${offset}"]`)?.focus();
    } catch (e) {
      if (selection !== select.seq) return;
      status.textContent = e.message;
      more.hidden = true;
    } finally {
      more.disabled = false;
    }
  }
  return loadPage(0);
}

let searchSeq = 0, searchResult = null;
function closeNameSearch(clear = false) {
  searchSeq++;
  searchResult = null;
  $('searchPanel').hidden = true;
  if (clear) $('searchInput').value = '';
}

function renderNameSearch() {
  $('searchInput').placeholder = L('按名字搜索', 'Search by name');
  if ($('searchPanel').hidden) return;
  const status = $('searchStatus'), list = $('searchItems');
  const result = searchResult;
  list.innerHTML = result?.items ? indexRows(result.items, 0, true) : '';
  if (!result) status.textContent = L('正在搜索…', 'Searching…');
  else if (result.needsScan) status.textContent = L('请先扫描一个文件夹或磁盘', 'Scan a folder or drive first');
  else if (result.failed) status.textContent = L('无法搜索扫描结果', 'Could not search the scan results');
  else if (!result.total) status.textContent = L('没有匹配的项目', 'No matches');
  else if (result.total > result.items.length) {
    const shown = fmtInt(result.items.length), total = fmtInt(result.total);
    status.textContent = L(`共 ${total} 项，显示最大的 ${shown} 项`, `Showing the largest ${shown} of ${total} matches`);
  } else {
    const total = fmtInt(result.total);
    status.textContent = L(`${total} 个匹配项`, `${total} ${pl(result.total, 'match', 'matches')}`);
  }
}

async function runNameSearch() {
  const name = $('searchInput').value;
  if (!name) return closeNameSearch();
  const seq = ++searchSeq;
  searchResult = S.status?.root ? null : { needsScan: true };
  $('searchPanel').hidden = false;
  renderNameSearch();
  $('searchItems').scrollTop = 0;
  if (searchResult) return;
  try {
    const result = await api(`/api/search?q=${encodeURIComponent(name)}`);
    if (seq !== searchSeq) return;
    searchResult = result;
  } catch {
    if (seq !== searchSeq) return;
    searchResult = { failed: true };
  }
  renderNameSearch();
}

function bindNameSearch() {
  const form = $('searchForm'), input = $('searchInput'), panel = $('searchPanel');
  form.hidden = false;
  form.closest('.topbar').classList.add('with-name-search');
  renderNameSearch();
  form.addEventListener('submit', (e) => { e.preventDefault(); runNameSearch(); });
  input.addEventListener('input', () => closeNameSearch());
  form.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && !panel.hidden) {
      e.preventDefault();
      e.stopPropagation();
      closeNameSearch();
      input.focus();
    }
  });
  $('searchClose').onclick = () => { closeNameSearch(); input.focus(); };
  $('searchItems').onclick = (e) => {
    const row = e.target.closest('button[data-i]');
    if (!row) return;
    const item = searchResult.items[+row.dataset.i];
    closeNameSearch();
    openIndexedItem(item);
  };
  document.addEventListener('pointerdown', (e) => {
    if (!panel.hidden && !form.contains(e.target)) closeNameSearch();
  });
}

function resetIndexQueries() {
  S.largest = null; S.largestRequest = null; S.navigation = null;
  S.agents = null; S.agentsRequest = null;
  renderAgents();
  S.fetchSeq++;
  closeNameSearch(true);
}

function copyText(s, msg) {
  const done = () => toast(msg || L('已复制路径', 'Path copied'));
  if (navigator.clipboard && navigator.clipboard.writeText) {
    navigator.clipboard.writeText(s).then(done).catch(() => fallbackCopy(s, done));
  } else fallbackCopy(s, done);
}
function fallbackCopy(s, done) {
  const ta = document.createElement('textarea');
  ta.value = s;
  ta.style.position = 'fixed';
  ta.style.opacity = '0';
  document.body.appendChild(ta);
  ta.select();
  try { document.execCommand('copy'); done(); } catch (e) { toast(L('复制失败', 'Copy failed')); }
  ta.remove();
}

/* ================================================================ 提示框 */
function showTooltip(n, cx, cy) {
  const tip = $('tooltip');
  if (!n) { tip.hidden = true; S.tooltipShown = false; return; }
  const wrap = $('mapwrap').getBoundingClientRect();
  if (S.tooltipNode !== n || tip.hidden) {
    S.tooltipNode = n;
    tip.innerHTML = tooltipHtml(n);
    tip.hidden = false;
    S.tooltipSize = [tip.offsetWidth, tip.offsetHeight];
  }
  S.tooltipShown = true;
  const [tw, th] = S.tooltipSize;
  let x = cx - wrap.left + 16, y = cy - wrap.top + 18;
  if (x + tw > wrap.width - 6) x = Math.max(6, cx - wrap.left - tw - 14);
  if (y + th > wrap.height - 6) y = Math.max(6, cy - wrap.top - th - 14);
  tip.style.transform = `translate(${Math.round(x)}px, ${Math.round(y)}px)`;
}

function tooltipHtml(n) {
  const parentSize = n.parent ? n.parent.s : n.s;
  const row = (key, value) => `<div class="t-row"><span class="k">${key}</span><span>${value}</span></div>`;
  const dot = (id) => `<span class="dot" style="background:${clsVar(id)}"></span>`;
  const lines = [];
  let name, path;
  if (n.t === 'a') {
    name = L(`${fmtInt(n.k)} 个较小的项目`, `${fmtInt(n.k)} smaller items`);
    path = L(`位于 ${n.parent ? n.parent.path : ''}`, `in ${n.parent ? n.parent.path : ''}`);
  } else {
    name = n.depth === 0 && n.path === S.root ? n.path : n.n;
    path = n.path;
  }
  const share = n.parent ? `<span class="k">${L(`占上级 ${pct(n.s, parentSize)}`, `${pct(n.s, parentSize)} of parent`)}</span>` : '';
  const ofView = S.tree && n !== S.tree && n.parent !== S.tree
    ? `<span class="k">${L(`占视图 ${pct(n.s, S.tree.s)}`, `${pct(n.s, S.tree.s)} of view`)}</span>` : '';
  lines.push(`<div class="t-row"><b class="t-size">${fmtBytes(n.s)}</b>${share}${ofView}</div>`);
  const also = n.c === RUNNING && n.sc != null
    ? `<span class="k">${L(`本身属于${esc(clsLabel(n.sc))}`, `otherwise ${esc(clsLabel(n.sc))}`)}</span>` : '';
  lines.push(`<div class="t-row"><span class="tag">${dot(n.c)}${esc(clsLabel(n.c))}</span>${also}</div>`);
  const tool = S.meta?.agents?.[toolOf(n)];
  if (tool) lines.push(row(L('AI 工具', 'AI tool'), esc(tool.name)));
  if (n.p) lines.push(row(L('使用者', 'Used by'), esc(n.p)));
  if (n.pk) lines.push(row(L('软件包', 'Package'), esc(n.pk)));
  if (n.t === 'd') {
    lines.push(row(L('包含', 'Contains'), L(`${fmtInt(n.nf)} 个文件，${fmtInt(n.nd)} 个文件夹`,
      `${fmtInt(n.nf)} ${pl(n.nf, 'file')}, ${fmtInt(n.nd)} ${pl(n.nd, 'folder')}`)));
    if (n.r) lines.push(`<div class="t-row">${dot(RUNNING)}<span>${L(`${fmtInt(n.r)} 个文件正在被使用`, `${fmtInt(n.r)} ${pl(n.r, 'file')} in use`)}</span></div>`);
    if (n.fl & 2) lines.push(`<div class="t-row"><span class="k">${L('独立分区的挂载点', 'Mount point of another partition')}</span></div>`);
  }
  return `<div class="t-name">${esc(name)}</div><div class="t-path">${esc(path)}</div>${lines.join('')}`;
}

/* ================================================================ 状态与扫描 */
function renderStatus() {
  const s = S.status;
  const el = $('status');
  updateMftUI();
  if (!s) return;
  const sep = '<span class="sep"></span>';
  const bits = [];
  if (!s.ready) bits.push(L('正在读取软件包数据库…', 'Reading the package database…'));
  if (s.state === 'scanning' && s.mft_records != null) {
    bits.push(L(`正在读取 MFT，已处理 <b>${fmtInt(s.mft_records)}</b> 条记录`,
      `Reading MFT, <b>${fmtInt(s.mft_records)}</b> ${pl(s.mft_records, 'record')} processed`),
      L(`${s.elapsed.toFixed(1)} 秒`, `${s.elapsed.toFixed(1)} s`));
  } else if (s.state === 'scanning') {
    bits.push(L(`正在扫描 <b>${fmtInt(s.files)}</b> 个文件`, `Scanning <b>${fmtInt(s.files)}</b> files`),
      `<b>${fmtBytes(s.bytes)}</b>`, L(`${s.elapsed.toFixed(1)} 秒`, `${s.elapsed.toFixed(1)} s`));
    if (s.current) bits.push(`<span class="path">${esc(s.current)}</span>`);
  } else if (s.state === 'done' || s.state === 'cancelled') {
    const el2 = s.elapsed.toFixed(1);
    bits.push(L(`${s.state === 'done' ? '扫描完成' : '已停止'}：<b>${fmtInt(s.files)}</b> 个文件，<b>${fmtInt(s.dirs)}</b> 个文件夹，用时 ${el2} 秒`,
      `${s.state === 'done' ? 'Scan complete' : 'Stopped'}: <b>${fmtInt(s.files)}</b> files, <b>${fmtInt(s.dirs)}</b> folders in ${el2} s`));
    if (s.fs_used && s.state === 'done') {
      bits.push(L(`已统计 <b>${fmtBytes(s.bytes)}</b> / 分区已用 ${fmtBytes(s.fs_used)}`,
        `Counted <b>${fmtBytes(s.bytes)}</b> of ${fmtBytes(s.fs_used)} used on the partition`));
    }
    if (s.denied) {
      const tip = s.admin ? '' : L(`（${osText().elevate}）`, ` (${osText().elevate})`);
      bits.push(`<span title="${esc((s.denied_samples || []).join('\n'))}">${L(`${fmtInt(s.denied)} 个文件夹无权读取`,
        `${fmtInt(s.denied)} ${pl(s.denied, 'folder')} not readable`)}${tip}</span>`);
    }
  } else if (s.state === 'error') {
    bits.push(L(`扫描出错：${esc(s.error || '')}`, `Scan failed: ${esc(s.error || '')}`));
  } else {
    bits.push(L('准备就绪', 'Ready'));
  }
  if (s.pkg && s.pkg.manager) {
    bits.push(s.pkg.manager === 'windows'
      ? L(`已登记 ${fmtInt(s.pkg.packages)} 个已安装程序`, `${fmtInt(s.pkg.packages)} installed programs registered`)
      : L(`${esc(s.pkg.label || s.pkg.manager)}：${fmtInt(s.pkg.packages)} 个软件包`,
        `${esc(s.pkg.label || s.pkg.manager)}: ${fmtInt(s.pkg.packages)} packages`));
  }
  if (s.procs && s.procs.refreshing && !s.procs.total) bits.push(L('正在读取运行中的程序…', 'Reading running programs…'));
  else if (s.procs && s.procs.total) {
    bits.push(L(`运行中 ${fmtInt(s.procs.total)} 个进程，${fmtInt(s.procs.files)} 个文件在使用`,
      `${fmtInt(s.procs.total)} processes running, ${fmtInt(s.procs.files)} files in use`));
  }
  const saved = S.fullIndex && s.saved;
  if (S.fullIndex) el.classList.toggle('has-saved-status', !!saved);
  if (saved) {
    if (!$('savedRescan')) {
      el.innerHTML = `<div class="saved-status-row"><span id="savedStatusNote"></span>
        <button id="savedRescan" type="button" class="btn small"></button></div>
        <div id="savedStatusDetails" class="saved-status-details"></div>`;
    }
    const relative = scanAge(saved.finished_at);
    const date = new Date(saved.finished_at * 1000).toLocaleString(L('zh-CN', 'en-US'));
    $('savedStatusNote').textContent = L(
      `这是${/^\d/.test(relative) ? ' ' : ''}${relative}保存的结果（${date}），数据可能已过时`,
      `Saved ${relative} (${date}); it may be out of date`);
    $('savedRescan').textContent = L('重新扫描', 'Rescan');
    $('savedRescan').onclick = () => startScan(s.root);
    $('savedStatusDetails').innerHTML = bits.join(sep);
  } else {
    el.innerHTML = bits.join(sep);
  }
}

function updateMftUI() {
  const reading = isReadingMft();
  const panel = $('mftProgress');
  const wasReading = !panel.hidden;
  panel.hidden = !reading;
  if (reading) {
    const count = fmtInt(S.status.mft_records);
    panel.innerHTML = `<div>${L('正在读取 MFT（NTFS 分区的文件总表）', 'Reading the MFT (the NTFS master file table)')}</div>
      <div>${L(`已处理 <b>${count}</b> 条记录`, `<b>${count}</b> ${pl(S.status.mft_records, 'record')} processed`)}</div>
      <div>${L('整张表读完后一次显示全部结果，通常只要几秒',
        'Everything appears at once when the whole table is read, usually within seconds')}</div>`;
  }
  if (reading !== wasReading) {
    renderLegend();
    renderTop();
  }
  if (reading) { stopMove(); showWaiting(true); }
}

function updateScanUI() {
  const scanning = S.status && S.status.state === 'scanning';
  $('progress').hidden = !scanning;
  $('cancelBtn').hidden = !scanning;
  $('scanBtn').textContent = scanning || (S.status && S.status.state !== 'idle') ? L('重新扫描', 'Rescan') : L('扫描', 'Scan');
  if (!scanning) showWaiting(false);
}

function schedulePoll(ms) {
  clearTimeout(S.pollTimer);
  S.pollTimer = setTimeout(poll, ms);
}

async function poll() {
  if (S.openingSaved) return;
  const revision = S.scanRevision;
  let status;
  try {
    status = await api('/api/status');
  } catch (e) {
    if (revision !== S.scanRevision) return;
    $('status').textContent = L('与 DiskMap 后台的连接已断开', 'Lost connection to the DiskMap backend');
    schedulePoll(3000);
    return;
  }
  if (revision !== S.scanRevision) return;
  const previous = S.status;
  S.status = status;
  renderStatus();
  updateScanUI();
  renderAgentBadge();
  const s = S.status;
  if (S.fullIndex && (previous?.saved || s.saved) &&
      (previous?.saved?.finished_at !== s.saved?.finished_at || previous?.root !== s.root)) {
    clearScanView();
    S.root = s.root;
    S.wasScanning = true;
  }
  if (s.root && s.state !== 'idle' && document.activeElement !== $('pathInput') && $('pathInput').value !== s.root) {
    $('pathInput').value = s.root;   // 扫描可能由 AI 助手发起
  }
  if (s.root && S.root && s.root !== S.root) {
    // 扫描范围变了（例如 AI 助手发起了新的扫描）：回到新扫描的根目录
    S.viewPath = null; S.root = s.root; S.selected = null; S.selectedPath = null;
    $('pathInput').value = s.root;
    select(null);
    if (S.fullIndex) {
      resetIndexQueries();
      renderTop();
      S.wasScanning = true;
    }
  }
  if (s.command && s.command.id > (S.cmdId || 0)) {
    S.cmdId = s.command.id;
    runAgentCommand(s.command);
  }
  if (s.state === 'scanning') {
    $('welcome').hidden = true;
    if (S.fullIndex && !S.wasScanning) {
      resetIndexQueries();
      S.lastLive = 0;
      renderTop();
    }
    const now = performance.now();
    if (!S.liveBusy && !S.navigation && now - S.lastLive > 1200) {
      S.lastLive = now;
      S.liveBusy = true;
      loadView(S.viewPath || s.root, { live: true }).finally(() => { S.liveBusy = false; });
    }
    S.wasScanning = true;
    schedulePoll(500);
  } else {
    if (S.fullIndex && s.state === 'done' && s.root && !$('welcome').hidden) {
      $('welcome').hidden = true;
      S.wasScanning = true;
    }
    if (S.wasScanning && !S.navigation) {
      S.wasScanning = false;
      await loadView(S.viewPath || s.root, { live: true });
      if (revision !== S.scanRevision) return;
      if (S.selected && (!S.fullIndex || S.selected.t !== 'a')) select(S.selected);
    }
    if (revision === S.scanRevision) schedulePoll(s.ready ? 2000 : 500);
  }
}

/* ================================================================ AI 助手 */
async function runAgentCommand(cmd) {
  if (cmd.action !== 'show' || !cmd.path) return;
  const path = await showPath(cmd.path);
  if (path) toast(L(`AI 助手：${cmd.note || `请看 ${path}`}`, `AI assistant: ${cmd.note || `look at ${path}`}`), 7000);
}

function renderAgentBadge() {
  const ago = S.status && S.status.agent_seen_ago;
  const active = ago != null && ago < 90;
  $('aiDot').hidden = !active;
  $('aiBtn').title = active
    ? L(`AI 助手 ${Math.round(ago)} 秒前读取了分析结果`, `An AI assistant read the results ${Math.round(ago)} s ago`)
    : L('把分析结果提供给 Claude 等 AI 助手', 'Give Claude and other AI assistants access to the results');
  const st = $('aiStatus');
  if (st) {
    const when = ago == null ? '' : ago < 60 ? L(`${Math.round(ago)} 秒前`, `${Math.round(ago)} s ago`)
      : L(`${Math.round(ago / 60)} 分钟前`, `${Math.round(ago / 60)} min ago`);
    st.textContent = ago == null ? L('还没有 AI 助手连接过。', 'No AI assistant has connected yet.')
      : L(`最近一次 AI 助手访问：${when}`, `Last AI access: ${when}`);
  }
}

function openAgentDialog() {
  const a = S.meta && S.meta.agent;
  if (!a) return;
  $('aiClaudeCode').textContent = a.claude_code;
  $('aiJson').textContent = a.json;
  $('aiReport').textContent = a.report;
  renderAgentBadge();
  $('aiDialog').showModal();
}

function clearScanView() {
  if (S.fullIndex) resetIndexQueries();
  S.tree = null; S.viewPath = null; S.selected = null; S.selectedPath = null; S.totals = null;
  S.pinned = null; S.hl = null;
  highlight();
  stopMove(); layout(); render(); select(null); renderCrumbs(); renderLegend(); renderTop();
}

async function startScan(path) {
  if (S.openingSaved) return;
  clearScanView();
  try {
    S.status = await api('/api/scan', {
      path,
      apparent: $('sizeMode').value === 'apparent',
      cross_fs: $('crossFs').checked,
    });
  } catch (e) {
    toast(e.message);
    return;
  }
  $('welcome').hidden = true;
  showWaiting(true);
  $('pathInput').value = S.status.root;
  S.lastLive = 0;
  if (S.fullIndex) {
    ++S.scanRevision;
    S.wasScanning = true;
  } else S.viewPath = S.status.root;
  renderStatus();
  updateScanUI();
  poll();
}

/* ================================================================ 保存的扫描 */
function scanAge(finishedAt) {
  const elapsed = Math.max(0, Math.floor(Date.now() / 1000 - finishedAt));
  if (elapsed < 5) return L('刚刚', 'just now');
  for (const [seconds, zh, en] of [[86400, '天', 'day'], [3600, '小时', 'hour'], [60, '分钟', 'minute'], [1, '秒', 'second']]) {
    if (elapsed >= seconds) {
      const n = Math.floor(elapsed / seconds);
      return L(`${fmtInt(n)} ${zh}前`, `${fmtInt(n)} ${pl(n, en)} ago`);
    }
  }
}

async function refreshSavedScans() {
  if (!S.fullIndex) return;
  const seq = ++S.savedListSeq;
  try {
    const { items } = await api('/api/saved');
    if (seq !== S.savedListSeq) return;
    S.savedScans = items;
    if (!$('welcome').hidden) renderDisks();
  } catch (e) { toast(e.message); }
}

async function openSavedScan(id, button) {
  if (!S.fullIndex || S.openingSaved) return;
  S.openingSaved = true;
  ++S.scanRevision;
  clearTimeout(S.pollTimer);
  button.disabled = true;
  try {
    S.status = await api('/api/saved/open', { id });
    S.cmdId = S.status.command?.id || 0;
    clearScanView();
    S.root = S.status.root;
    $('welcome').hidden = true;
    $('pathInput').value = S.root;
    S.lastLive = 0;
    renderStatus();
    updateScanUI();
    S.wasScanning = !(await loadView(''));
  } catch (e) {
    toast(e.message);
    await refreshSavedScans();
  } finally {
    S.openingSaved = false;
    button.disabled = false;
    poll();
  }
}

async function deleteSavedScan(id, button) {
  if (!S.fullIndex || S.openingSaved) return;
  button.disabled = true;
  try {
    await api('/api/saved/delete', { id });
    S.savedScans = S.savedScans.filter((item) => item.id !== id);
    renderDisks();
  } catch (e) {
    toast(e.message);
    await refreshSavedScans();
  } finally {
    button.disabled = false;
  }
}

function savedScanActions(item) {
  return `<div class="saved-actions">
    <button type="button" class="btn small" data-open-saved="${esc(item.id)}">${L('打开上次结果', 'Open last result')}</button>
    <button type="button" class="btn ghost small" data-delete-saved="${esc(item.id)}"
      aria-label="${L('删除保存的结果', 'Delete saved result')}">${L('删除', 'Delete')}</button>
  </div>`;
}

function bindSavedScanActions(container) {
  container.querySelectorAll('[data-open-saved]').forEach((button) => {
    button.onclick = () => openSavedScan(button.dataset.openSaved, button);
  });
  container.querySelectorAll('[data-delete-saved]').forEach((button) => {
    button.onclick = () => deleteSavedScan(button.dataset.deleteSaved, button);
  });
}

function renderOtherSavedScans(items) {
  let section = $('savedOther');
  if (!items.length) {
    section?.remove();
    return;
  }
  if (!section) {
    section = document.createElement('section');
    section.id = 'savedOther';
    $('disks').after(section);
  }
  section.innerHTML = `<h2>${L('其他保存的结果', 'Other saved results')}</h2>
    <ul class="saved-list">${items.map((item) => `<li class="saved-item">
      <div class="saved-item-copy">
        <div class="saved-item-path">${esc(item.root)}</div>
        <div class="saved-note">${L(`${scanAge(item.finished_at)}扫描，${fmtInt(item.files)} 个文件，${fmtBytes(item.bytes)}`,
    `Scanned ${scanAge(item.finished_at)}: ${fmtInt(item.files)} ${pl(item.files, 'file')}, ${fmtBytes(item.bytes)}`)}</div>
      </div>
      ${savedScanActions(item)}
    </li>`).join('')}</ul>`;
  bindSavedScanActions(section);
}

function renderDisks() {
  const box = $('disks');
  const home = S.meta.home;
  const win = S.meta.os === 'windows';
  const cards = S.meta.disks.map((d) => {
    const letter = d.path.replace(/\\$/, '');
    let title = d.path;
    if (win) title = d.system ? L(`系统盘 (${letter})`, `System drive (${letter})`) : L(`本地磁盘 (${letter})`, `Local disk (${letter})`);
    else if (d.system) title = L('整个系统', 'Entire system');
    else if (S.meta.os === 'macos' && d.path.startsWith('/Volumes/')) title = d.path.slice(9);
    return {
      path: d.path, title,
      sub: win ? d.fstype.toUpperCase() : `${d.source} (${d.fstype})`,
      used: d.used, total: d.total, free: d.free,
    };
  });
  cards.push({ path: home, title: L('我的主目录', 'My home folder'), sub: home });
  const saved = S.fullIndex ? S.savedScans : [];
  const attached = new Set();
  box.innerHTML = cards.map((c, i) => {
    const button = `
    <button class="disk" data-i="${i}">
      <div class="d-top"><span class="d-path">${esc(c.title)}</span>${c.total ? `<span class="d-fs">${esc(c.path)}</span>` : ''}</div>
      <div class="d-sub">${esc(c.sub)}</div>
      ${c.total ? `<div class="d-bar"><i style="width:${(c.used / c.total) * 100}%"></i></div>
      <div class="d-nums">${L(`已用 ${fmtBytes(c.used)} / ${fmtBytes(c.total)}，剩余 ${fmtBytes(c.free)}`,
        `${fmtBytes(c.used)} of ${fmtBytes(c.total)} used, ${fmtBytes(c.free)} free`)}</div>`
    : `<div class="d-nums" style="margin-top:10px">${L('只扫描个人文件', 'Personal files only')}</div>`}
    </button>`;
    const item = saved.find((item) => i === cards.length - 1 ? item.card?.kind === 'home'
      : item.card?.kind === 'disk' && item.card.path === c.path);
    if (!item) return button;
    attached.add(item.id);
    const age = scanAge(item.finished_at);
    return `<div class="disk-with-saved">${button}<div class="disk-saved-footer">
      <div class="saved-note">${L(`上次扫描：${age}`, `Last scan: ${age}`)}</div>
      ${savedScanActions(item)}
    </div></div>`;
  }).join('');
  box.querySelectorAll('.disk').forEach((b) => {
    b.onclick = () => {
      const c = cards[+b.dataset.i];
      $('pathInput').value = c.path;
      startScan(c.path);
    };
  });
  if (S.fullIndex) {
    $('welcome').classList.toggle('has-saved-scans', saved.length > 0);
    if (attached.size) bindSavedScanActions(box);
    renderOtherSavedScans(saved.filter((item) => !attached.has(item.id)));
  }
}

/* ================================================================ 欢迎页示意图 */
/* 用虚构的数据画一张小地图，说明方框和颜色怎么看；打开页面时搭起来一次，之后静止 */
const sample = { list: [], stop: null };
const SAMPLE_TREE = () => {
  const f = (n, s, c) => ({ t: 'f', n, s: s * 2 ** 30, c });
  const d = (n, c, ch, extra) => ({ t: 'd', n, c, ch, s: ch.reduce((all, x) => all + x.s, 0), ...extra });
  const tree = d('C:\\', 4, [
    d(L('视频', 'Videos'), 4, [f(L('旅行.mp4', 'trip.mp4'), 15, 4), f(L('毕业典礼.mkv', 'graduation.mkv'), 9, 4), f('demo.mov', 5, 4)]),
    d(L('程序', 'Programs'), 2, [f('game.pak', 17, 2), f('editor.exe', 6, 1), f('assets.bin', 6, 2)]),
    d(L('缓存', 'Cache'), 5, [f('data_1', 7, 5), f('data_2', 4, 5), f('old.log', 3, 5)]),
    d('.claude', 7, [f('sessions', 6, 7), f('worktrees', 4, 7)], { ag: 0 }),
    f('hiberfil.sys', 9, 0),
    d(L('设置', 'Settings'), 3, [f('keys', 2, 3), f('app.ini', 1.5, 3)]),
  ]);
  prep(tree, null, 'sample');
  return tree;
};

function drawSample(animate) {
  const canvas = $('sample');
  const { width, height } = canvas.getBoundingClientRect();
  sample.stop?.();
  if (width < 60) return;
  const g = canvas.getContext('2d');
  canvas.width = Math.round(width * S.dpr);
  canvas.height = Math.round(height * S.dpr);
  sample.list = arrange(SAMPLE_TREE(), width, height);
  sample.stop = Motion.run(animate ? 1500 : 0, (t) => {
    g.setTransform(S.dpr, 0, 0, S.dpr, 0, 0);
    g.clearRect(0, 0, width, height);
    g.textBaseline = 'middle';
    sample.list.forEach((n, i) => {
      const own = Motion.ease.out(Math.min(1, Math.max(0, (t - (i / sample.list.length) * 0.6) / 0.4)));
      if (own <= 0) return;
      const grow = 0.7 + 0.3 * own;
      paintBox(g, n, ...snapBox(n.x + n.w * (1 - grow) / 2, n.y + n.h * (1 - grow) / 2, n.w * grow, n.h * grow), own, own === 1 ? 1 : 0, S.dpr);
    });
    g.globalAlpha = 1;
  });
}

/* ================================================================ 菜单、主题 */
const menus = [];
function bindMenu(button, menu, onOpen) {
  const close = (focus) => {
    if (menu.hidden) return;
    menu.hidden = true;
    button.setAttribute('aria-expanded', 'false');
    if (focus) button.focus();
  };
  menus.push({ button, menu, close });
  button.addEventListener('click', () => {
    const open = menu.hidden;
    menus.forEach((other) => other.close());
    if (!open) return;
    onOpen?.();
    menu.hidden = false;
    button.setAttribute('aria-expanded', 'true');
  });
}
const openMenu = () => menus.find(({ menu }) => !menu.hidden);

function applyTheme(id) {
  Theme.set(id);
  refreshTheme();
  saveSettings({ theme: Theme.choice, background: Theme.current.ui.bg });
}

function refreshTheme() {
  buildPalette();
  setFonts();
  repaint();
  if (!$('welcome').hidden) drawSample(false);
  renderThemeMenu();
}

/** 依次保存，后选的一定最后写入；上一次还没存完时，把新的改动攒在一起。 */
let unsaved = null, saving = false;
async function saveSettings(body) {
  unsaved = { ...unsaved, ...body };
  if (saving) return;
  saving = true;
  while (unsaved) {
    const next = unsaved;
    unsaved = null;
    try {
      const saved = await api('/api/settings', next);
      if (saved.warning) toast(L(`设置没有保存：${saved.warning}`, `Settings were not saved: ${saved.warning}`));
    } catch (e) { toast(e.message); }
  }
  saving = false;
}

function renderThemeMenu() {
  const thumb = (theme) => [0, 4, 2, 5, 7, 3].map((id) => `<i style="background:${theme.cls[id]}"></i>`).join('');
  const vars = (theme) => `--t-map:${theme.ui.map};--t-border:${theme.ui.border}`;
  const card = (id, name, theme, extra = '') => `<button type="button" class="theme-card" role="radio"
      aria-checked="${Theme.choice === id}" data-theme-id="${id}">
      <span class="thumb" style="${vars(theme)}">${thumb(theme)}${extra}</span><span>${name}</span></button>`;
  const light = Theme.resolve('paper'), dark = Theme.resolve('ink');
  $('themeList').innerHTML = card('auto', L('跟随系统', 'System'), light, `<span class="half" style="${vars(dark)}">${thumb(dark)}</span>`)
    + THEMES.map((theme) => card(theme.id, L(theme.name[0], theme.name[1]), theme)).join('');
  for (const button of $('motionChoice').children) button.setAttribute('aria-checked', button.dataset.motion === Motion.setting);
}

function bindTheme() {
  bindMenu($('themeBtn'), $('themeMenu'), renderThemeMenu);
  $('themeList').addEventListener('click', (e) => {
    const card = e.target.closest('[data-theme-id]');
    if (!card || card.dataset.themeId === Theme.choice) return;
    // 用键盘选择时没有点击位置，从卡片中心展开
    const r = card.getBoundingClientRect();
    const [x, y] = e.clientX || e.clientY ? [e.clientX, e.clientY] : [r.left + r.width / 2, r.top + r.height / 2];
    Motion.reveal(() => applyTheme(card.dataset.themeId), x, y);
  });
  // 方向键在卡片间移动，和单选按钮一致
  $('themeList').addEventListener('keydown', (e) => {
    const step = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: 4, ArrowUp: -4 }[e.key];
    const cards = [...$('themeList').children], at = cards.indexOf(document.activeElement);
    if (!step || at < 0) return;
    e.preventDefault();
    cards[(at + step + cards.length) % cards.length].focus();
  });
  $('motionChoice').addEventListener('click', (e) => {
    const button = e.target.closest('[data-motion]');
    if (!button) return;
    Motion.set(button.dataset.motion);
    renderThemeMenu();
    saveSettings({ motion: Motion.setting });
  });
  Theme.onSystemChange(refreshTheme);
}

/* ================================================================ 事件 */
function bindEvents() {
  overlay.addEventListener('mousemove', (e) => {
    const r = overlay.getBoundingClientRect();
    S.mouse = { x: e.clientX - r.left, y: e.clientY - r.top, cx: e.clientX, cy: e.clientY };
    const n = hit(S.mouse.x, S.mouse.y);
    setHover(n);
    showTooltip(n, e.clientX, e.clientY);
  });
  overlay.addEventListener('mouseleave', () => {
    S.mouse = null;
    setHover(null);
    showTooltip(null);
  });
  overlay.addEventListener('click', (e) => {
    if (move?.camera) return;
    const n = hit(e.offsetX, e.offsetY);
    if (n) select(n);
  });
  overlay.addEventListener('dblclick', (e) => {
    if (move?.camera) return;
    const n = hit(e.offsetX, e.offsetY);
    if (n) enter(n.t === 'a' ? n.parent : n);
  });
  overlay.addEventListener('contextmenu', (e) => { e.preventDefault(); goUp(); });

  $('upBtn').onclick = goUp;
  $('scanForm').addEventListener('submit', (e) => {
    e.preventDefault();
    const p = $('pathInput').value.trim();
    if (p) startScan(p);
  });
  $('cancelBtn').onclick = () => api('/api/cancel', {}).then(() => poll()).catch((e) => toast(e.message));
  $('procBtn').onclick = async () => {
    try {
      S.status = await api('/api/refresh-procs', {});
      renderStatus();
      if (S.viewPath) await loadView(S.viewPath, { live: true });
      if (S.selected) select(S.selected);
      toast(L(`已刷新：${S.status.procs.total} 个进程，${S.status.procs.files} 个文件正在使用`,
        `Refreshed: ${S.status.procs.total} processes, ${S.status.procs.files} files in use`));
    } catch (e) { toast(e.message); }
  };

  for (const el of [$('legend'), $('mix')]) {
    el.addEventListener('mouseover', (e) => {
      const row = e.target.closest('[data-c]');
      if (!row) return;
      S.hl = +row.dataset.c;
      highlight();
      renderLegendClasses();
    });
    el.addEventListener('mouseleave', () => { S.hl = null; highlight(); renderLegendClasses(); });
    el.addEventListener('click', (e) => {
      const row = e.target.closest('[data-c]');
      if (!row) return;
      const c = +row.dataset.c;
      S.pinned = S.pinned === c ? null : c;
      highlight();
      renderLegendClasses();
      reportUiState();
    });
  }
  bindAgents();
  bindTheme();
  bindMenu($('optionsBtn'), $('optionsMenu'));

  $('aiBtn').onclick = openAgentDialog;
  $('aiClose').onclick = () => $('aiDialog').close();
  $('aiDialog').addEventListener('click', (e) => { if (e.target === $('aiDialog')) $('aiDialog').close(); });
  document.querySelectorAll('[data-copy]').forEach((b) => {
    b.onclick = () => copyText($(b.dataset.copy).textContent, L('已复制', 'Copied'));
  });
  $('langBtn').onclick = () => setLang(LANG === 'en' ? 'zh' : 'en');

  document.addEventListener('pointerdown', (e) => {
    const open = openMenu();
    if (open && !open.menu.contains(e.target) && !open.button.contains(e.target)) open.close();
  });
  document.addEventListener('keydown', (e) => {
    const open = openMenu();
    if (open && e.key === 'Escape') { e.preventDefault(); open.close(true); return; }
    if (e.target.closest('input, select, textarea, dialog')) return;
    if (S.fullIndex && e.target.closest('button') && e.key === 'Enter') return;
    if (e.key === 'Backspace' || e.key === 'Escape' || (e.altKey && e.key === 'ArrowLeft')) {
      e.preventDefault();
      goUp();
    } else if (e.key === 'Enter' && S.selected) {
      enter(S.selected);
    }
  });

  let rt = 0;
  new ResizeObserver(() => {
    cancelAnimationFrame(rt);
    rt = requestAnimationFrame(() => { resize(); if (!$('welcome').hidden) drawSample(false); });
  }).observe($('mapwrap'));
}

/* 切换语言：保存到后台（下次启动和 AI 接口沿用），然后重画所有文字 */
async function setLang(lang) {
  try {
    await api('/api/settings', { lang });
    S.meta = await api('/api/meta');
  } catch (e) { toast(e.message); return; }
  LANG = lang;
  applyStaticLang();
  renderWelcome();
  drawSample(false);
  renderLegend();
  renderTop();
  renderCrumbs();
  renderStatus();
  updateScanUI();
  renderAgentBadge();
  renderThemeMenu();
  if (S.fullIndex) renderNameSearch();
  select(S.selected && S.selected.path === S.selectedPath ? S.selected : null);
  if (S.viewPath) await loadView(S.viewPath, { live: true });   // 方框里的文字和进程说明
  else render();
}

function renderWelcome() {
  $('welcomeHint').innerHTML = L('', ' ') + osText().hint;
  renderDisks();
}

function supportsFullIndex(meta) {
  const version = /^(\d+)(?:\.|$)/.exec(meta.version);
  return version !== null && Number(version[1]) >= 2;
}

async function init() {
  applyStaticLang();
  buildPalette();
  setFonts();
  bindEvents();
  resize();
  $('detail').innerHTML = detailPlaceholder();
  try {
    S.meta = await api('/api/meta');
  } catch (e) {
    $('status').textContent = L(`无法连接 DiskMap 后台：${e.message}`, `Cannot reach the DiskMap backend: ${e.message}`);
    return;
  }
  if (S.meta.lang && S.meta.lang !== LANG) {
    LANG = S.meta.lang;
    applyStaticLang();
    $('detail').innerHTML = detailPlaceholder();
  }
  SEP = S.meta.sep || '/';
  S.fullIndex = supportsFullIndex(S.meta);
  if (S.fullIndex) bindNameSearch();
  document.documentElement.dataset.os = S.meta.os;
  $('version').textContent = S.meta.version;
  if (!S.status || S.status.state === 'idle') $('pathInput').value = S.meta.system_root;
  renderWelcome();
  renderLegend();
  renderTop();
  S.status = await api('/api/status');
  S.cmdId = S.status.command ? S.status.command.id : 0;   // 打开前的旧指令不再执行
  renderStatus();
  updateScanUI();
  renderAgentBadge();
  if (S.status.state !== 'idle') {
    $('welcome').hidden = true;
    $('pathInput').value = S.status.root;
    const want = new URLSearchParams(location.search).get('view');
    const ok = want && await loadView(want);
    if (!ok) await loadView(S.status.root);
    S.wasScanning = S.status.state === 'scanning';
  } else {
    drawSample(true);
    if (S.fullIndex) refreshSavedScans();
  }
  poll();
}

// 浏览器模式下，页面关闭后后台程序会自动退出
window.addEventListener('pagehide', () => {
  try { navigator.sendBeacon(`/api/bye?t=${encodeURIComponent(TOKEN)}`); } catch (e) { /* 忽略 */ }
});

init();
