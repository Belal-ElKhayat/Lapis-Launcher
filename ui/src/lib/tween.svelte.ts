/**
 * Eased number tween for tickers and progress readouts.
 * Animates with requestAnimationFrame; jumps instantly when duration is 0
 * (used when animations are turned off).
 */
export class Tween {
  value = $state(0);
  private raf = 0;
  private from = 0;
  private to = 0;
  private start = 0;
  private dur = 0;

  constructor(initial = 0) {
    this.value = initial;
    this.from = initial;
    this.to = initial;
  }

  set(target: number, duration = 280) {
    if (!Number.isFinite(target)) return;
    if (duration <= 0 || typeof requestAnimationFrame === 'undefined') {
      cancelAnimationFrame(this.raf);
      this.value = target;
      this.from = target;
      this.to = target;
      return;
    }
    if (target === this.to) return;
    this.from = this.value;
    this.to = target;
    this.start = performance.now();
    this.dur = duration;
    cancelAnimationFrame(this.raf);
    const step = (now: number) => {
      const t = Math.min(1, (now - this.start) / this.dur);
      const eased = 1 - Math.pow(1 - t, 3);
      this.value = this.from + (this.to - this.from) * eased;
      if (t < 1) this.raf = requestAnimationFrame(step);
    };
    this.raf = requestAnimationFrame(step);
  }

  dispose() {
    cancelAnimationFrame(this.raf);
  }
}
