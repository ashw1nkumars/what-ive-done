import { useEffect, useRef } from "react";

const DOTS = 12;
const SIZE = 16;

/** 16px ring of 12 dots; rotates in the accent color while events arrive, still and faint when idle. */
export function Pulse({ active }: { active: boolean }) {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx) return;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = SIZE * dpr;
    canvas.height = SIZE * dpr;
    const css = getComputedStyle(document.documentElement);
    const accent = css.getPropertyValue("--accent").trim();
    const faint = css.getPropertyValue("--faint").trim();
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

    const draw = (angle: number) => {
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, SIZE, SIZE);
      for (let i = 0; i < DOTS; i++) {
        const a = angle + (i / DOTS) * Math.PI * 2;
        // The trailing dots fade so the rotation reads as motion.
        const fade = active ? 0.25 + 0.75 * (1 - i / DOTS) : 1;
        ctx.globalAlpha = fade;
        ctx.fillStyle = active ? accent : faint;
        ctx.beginPath();
        ctx.arc(SIZE / 2 + Math.cos(a) * 6, SIZE / 2 + Math.sin(a) * 6, 1, 0, Math.PI * 2);
        ctx.fill();
      }
    };

    draw(-Math.PI / 2);
    if (!active || reduce) return;
    let raf = 0;
    let last = 0;
    const t0 = performance.now();
    const frame = (now: number) => {
      raf = requestAnimationFrame(frame);
      if (now - last < 1000 / 60 - 1) return;
      last = now;
      draw(-Math.PI / 2 + (((now - t0) / 2400) % 1) * Math.PI * 2);
    };
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  }, [active]);

  return <canvas ref={ref} className="pulse" width={SIZE} height={SIZE} aria-hidden="true" />;
}
