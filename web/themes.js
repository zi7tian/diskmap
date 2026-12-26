'use strict';
/* 主题。在 <head> 里同步执行，首次绘制之前就把颜色写进 CSS 变量，启动时不会先闪一下别的底色。
 *
 * 换主题只改底色和色调，不改颜色的含义：绿色始终是可以清理的缓存，紫色始终是不能动的系统核心。
 * 每个主题的八个类别颜色都按同一标准算出来：正常视觉、红色盲、绿色盲三种情况下，任意两类都能分清
 * （OKLab 色差正常视觉 ≥ 15，模拟色盲 ≥ 8）。改动颜色后请重新核对，不要只凭眼睛挑。
 */

/* cls 的顺序与类别编号一致：系统核心、正在使用、系统文件、配置文件、用户数据、缓存/临时、其他、AI 助手 */
const THEMES = [
  {
    id: 'paper', name: ['素白', 'Paper'], dark: false,
    ui: { bg: '#f2f2f2', sheet: '#ffffff', map: '#e7e7e7', raised: '#ffffff', sunken: '#f3f3f3', hover: '#ebebeb',
      border: '#e0e0e0', text: '#1b1b1b', muted: '#666666', faint: '#8f8f8f', accent: '#1b1b1b', onAccent: '#ffffff' },
    cls: ['#7a43c9', '#d42236', '#e9821e', '#f4d140', '#1e87eb', '#33b370', '#808286', '#ed81bb'],
  },
  {
    id: 'ink', name: ['墨黑', 'Ink'], dark: true,
    ui: { bg: '#181818', sheet: '#1f1f1f', map: '#111111', raised: '#262626', sunken: '#2a2a2a', hover: '#303030',
      border: '#323232', text: '#ededed', muted: '#a3a3a3', faint: '#777777', accent: '#ededed', onAccent: '#161616' },
    cls: ['#8559cd', '#e33c39', '#e39139', '#eed66d', '#629dea', '#55bb86', '#75787c', '#f8a2ca'],
  },
  {
    id: 'midnight', name: ['深海', 'Midnight'], dark: true,
    ui: { bg: '#0d1420', sheet: '#121b2a', map: '#090f19', raised: '#18243a', sunken: '#1a2538', hover: '#213049',
      border: '#223048', text: '#e1e9f4', muted: '#94a5bd', faint: '#687b96', accent: '#7fb6ff', onAccent: '#081222' },
    cls: ['#895cdc', '#e24347', '#eb9245', '#ebd97f', '#38a0fa', '#59c599', '#5e6d83', '#f1abdd'],
  },
  {
    id: 'sakura', name: ['樱', 'Sakura'], dark: false,
    ui: { bg: '#fceef2', sheet: '#fffafb', map: '#f7dfe6', raised: '#ffffff', sunken: '#fdf0f4', hover: '#fae3ea',
      border: '#f3d8e0', text: '#3d2a31', muted: '#82626d', faint: '#ab8a95', accent: '#c94f7c', onAccent: '#ffffff' },
    cls: ['#8f59c6', '#e44443', '#ed9424', '#ebda8c', '#4796f8', '#4abd7d', '#938a8e', '#f68fc6'],
  },
  {
    id: 'terrain', name: ['山野', 'Terrain'], dark: false,
    ui: { bg: '#e8ece1', sheet: '#f7f8f3', map: '#d8dfcd', raised: '#fdfdfa', sunken: '#eceee5', hover: '#e1e6d8',
      border: '#d3dac8', text: '#24302a', muted: '#5a685c', faint: '#87937f', accent: '#3f7350', onAccent: '#ffffff' },
    cls: ['#704a84', '#b83530', '#df820c', '#d8cf7a', '#107dcb', '#33b872', '#818172', '#e193bb'],
  },
  {
    id: 'blueprint', name: ['蓝图', 'Blueprint'], dark: true,
    ui: { bg: '#0b2c52', sheet: '#0f3560', map: '#092545', raised: '#15406f', sunken: '#174271', hover: '#1d4d82',
      border: '#245386', text: '#eaf3fd', muted: '#adc8e4', faint: '#7fa1c5', accent: '#cbe6ff', onAccent: '#0a2647' },
    cls: ['#a87cf2', '#ee555a', '#eaac54', '#f5f28d', '#6cbfff', '#69dfa8', '#8f9193', '#ffcbe9'],
  },
  {
    id: 'neon', name: ['霓虹', 'Neon'], dark: true,
    ui: { bg: '#060608', sheet: '#0d0d12', map: '#030304', raised: '#16161e', sunken: '#17171f', hover: '#20202b',
      border: '#26262f', text: '#f3f3f7', muted: '#a2a2b0', faint: '#74748a', accent: '#c9acff', onAccent: '#120a22' },
    cls: ['#8443fe', '#f43f30', '#fb9520', '#f4f33d', '#1aa1fd', '#02f598', '#5d5f63', '#ff67be'],
  },
];

const CLASS_KEYS = ['core', 'running', 'system', 'config', 'user', 'cache', 'other', 'agent'];

const Theme = (() => {
  const root = document.documentElement;
  const prefersDark = matchMedia('(prefers-color-scheme: dark)');
  const byId = new Map(THEMES.map((theme) => [theme.id, theme]));
  // 旧版后台不替换占位符，按“跟随系统”处理。
  let choice = byId.has(window.DISKMAP_THEME) ? window.DISKMAP_THEME : 'auto';

  const resolve = (id) => byId.get(id) || byId.get(prefersDark.matches ? 'ink' : 'paper');

  function paint() {
    const theme = resolve(choice);
    for (const [key, value] of Object.entries(theme.ui)) {
      root.style.setProperty(`--${key.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}`, value);
    }
    theme.cls.forEach((color, i) => root.style.setProperty(`--c-${CLASS_KEYS[i]}`, color));
    root.style.colorScheme = theme.dark ? 'dark' : 'light';
    root.dataset.tone = theme.dark ? 'dark' : 'light';
    return theme;
  }

  paint();
  return {
    get choice() { return choice; },
    get current() { return resolve(choice); },
    resolve,
    set(id) { choice = byId.has(id) ? id : 'auto'; return paint(); },
    /** 系统的明暗切换只影响“跟随系统”。 */
    onSystemChange(callback) {
      prefersDark.addEventListener('change', () => { if (choice === 'auto') { paint(); callback(); } });
    },
  };
})();

/* ================================================================ 颜色计算（OKLab） */
const Color = (() => {
  const toLinear = (v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
  const toGamma = (v) => (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055);
  const clamp = (v) => Math.min(1, Math.max(0, v));

  function parse(hex) {
    const n = parseInt(hex.trim().slice(1), 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  }
  function toLab(hex) {
    const [r, g, b] = parse(hex).map((v) => toLinear(v / 255));
    const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
    const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
    const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
    return [
      0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
      1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
      0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
    ];
  }
  function fromLab([L, a, b]) {
    const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3;
    const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3;
    const s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
    return `#${[
      4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
      -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
      -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
    ].map((v) => Math.round(clamp(toGamma(clamp(v))) * 255).toString(16).padStart(2, '0')).join('')}`;
  }
  /** 按比例混合，amount 是 a 的份量。 */
  function mix(a, b, amount) {
    const x = toLab(a), y = toLab(b);
    return fromLab(x.map((v, i) => v * amount + y[i] * (1 - amount)));
  }
  /**
   * 文件夹的底色：深浅靠近主题底色，色相保持类别自己的。直接混合在有颜色的底上会跑色，
   * 例如橙色混进蓝底变成灰色，看起来就成了“其他”。
   */
  function tint(color, base, amount) {
    const x = toLab(color), y = toLab(base);
    const keep = (1 - amount) * 0.22;
    return fromLab([x[0] * amount + y[0] * (1 - amount), x[1] * amount + y[1] * keep, x[2] * amount + y[2] * keep]);
  }
  function lighten(hex, delta) {
    const [L, a, b] = toLab(hex);
    return fromLab([Math.min(0.98, Math.max(0.05, L + delta)), a, b]);
  }
  function luminance(hex) {
    const [r, g, b] = parse(hex).map((v) => toLinear(v / 255));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  }
  /** 在这个底色上更清楚的文字颜色。 */
  function ink(hex) {
    const L = luminance(hex);
    return (L + 0.05) / 0.05 > 1.05 / (L + 0.05) ? 'rgba(10,10,12,.9)' : 'rgba(255,255,255,.96)';
  }
  return { mix, tint, lighten, ink };
})();
