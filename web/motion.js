'use strict';
/* 动画的公共部分。动画只用来说明“什么变了”：扫描时方框长大、进出文件夹时镜头推拉、数字变化。
 *
 * 三种情况下直接跳到结果：用户关闭了动画，系统要求减少动态效果，或窗口在后台。后台窗口里
 * requestAnimationFrame 会停住，任何等待动画结束的代码都不能依赖它一定会执行。
 */
const Motion = (() => {
  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  const root = document.documentElement;
  let setting = ['auto', 'on', 'off'].includes(window.DISKMAP_MOTION) ? window.DISKMAP_MOTION : 'auto';

  const allowed = () => setting === 'on' || (setting === 'auto' && !reduced.matches);
  const sync = () => { root.dataset.motion = allowed() ? 'on' : 'off'; };
  sync();
  reduced.addEventListener('change', sync);

  const ease = {
    out: (t) => 1 - (1 - t) ** 3,
    inOut: (t) => (t < 0.5 ? 4 * t ** 3 : 1 - (-2 * t + 2) ** 3 / 2),
  };

  /**
   * 逐帧调用 frame(t)，t 从 0 到 1（线性，缓动由调用方决定），保证最后一次是 1。
   * 返回停止函数；停止后不再调用 frame。连续几帧太慢时提前结束，慢机器上宁可少一段动画也不拖住操作。
   */
  function run(ms, frame, done) {
    if (ms <= 0 || !allowed() || document.hidden) {
      frame(1);
      done?.();
      return () => {};
    }
    let id = 0, guard = 0, start = null, last = null, slow = 0, over = false;
    const end = () => {
      over = true;
      cancelAnimationFrame(id);
      clearTimeout(guard);
      document.removeEventListener('visibilitychange', onHide);
    };
    const finish = () => {
      if (over) return;
      end();
      frame(1);
      done?.();
    };
    const onHide = () => { if (document.hidden) finish(); };
    const step = (now) => {
      if (over) return;
      start ??= now;
      slow = last !== null && now - last > 45 ? slow + 1 : 0;
      last = now;
      const t = (now - start) / ms;
      if (t >= 1 || slow >= 4) { finish(); return; }
      frame(t);
      id = requestAnimationFrame(step);
    };
    document.addEventListener('visibilitychange', onHide);
    // 窗口被完全遮住时动画帧会停，而 document.hidden 不一定为真；到点还没走完就直接给出结果。
    guard = setTimeout(finish, ms + 300);
    id = requestAnimationFrame(step);
    return end;
  }

  /* 数字滚动：元素上记着正在显示的数值，新值从那里接着走。 */
  const counters = new WeakMap();
  function count(el, value, format) {
    const state = counters.get(el) || { shown: value, stop: null };
    counters.set(el, state);
    state.stop?.();
    const from = state.shown;
    if (from === value) { el.textContent = format(value); return; }
    state.stop = run(420, (t) => {
      state.shown = t === 1 ? value : from + (value - from) * ease.out(t);
      el.textContent = format(state.shown);
    });
  }

  /** 整页换色，新画面从点击的位置向外展开；不支持视图过渡的浏览器直接切换。 */
  function reveal(change, x, y) {
    if (!allowed() || document.hidden || !document.startViewTransition) { change(); return; }
    const radius = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
    document.startViewTransition(change).ready.then(() => {
      root.animate(
        { clipPath: [`circle(0px at ${x}px ${y}px)`, `circle(${radius}px at ${x}px ${y}px)`] },
        { duration: 520, easing: 'cubic-bezier(.3,0,.2,1)', pseudoElement: '::view-transition-new(root)' },
      );
    }).catch(() => { /* 过渡被打断时画面已经切换完成 */ });
  }

  return {
    ease, run, count, reveal,
    get enabled() { return allowed() && !document.hidden; },
    get setting() { return setting; },
    set(value) { setting = value; sync(); },
  };
})();
