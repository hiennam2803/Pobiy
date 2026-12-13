import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import pobiyIcon from "../assets/pobiycolor.png";
import { assetUrl, facingFlip, lookOf, type ModelView } from "../lib/models";
import { Icon } from "./ui";

/* Các sân khấu xem thử nhỏ trong trang Cài đặt.
   Hiệu ứng (vệt, nền, chữ Z) vẽ bằng canvas; nhân vật là thẻ <img> đặt chồng lên để GIF chạy đúng animation
   của nhân vật đang chọn (đứng yên, đi bộ, bay, ngủ...). Chưa có nhân vật thì dùng logo tạm. */

type Ctx = CanvasRenderingContext2D;
const INK = "#17172B";

/** Nhân vật đang chọn (nạp lại khi cửa sổ được focus, để đổi nhân vật xong quay lại là thấy ngay). */
function useCurrentModel(): ModelView | null {
  const [m, setM] = useState<ModelView | null>(null);
  useEffect(() => {
    let alive = true;
    const load = () => {
      invoke<ModelView | null>("get_current_model")
        .then((v) => alive && setM(v))
        .catch(() => {});
    };
    load();
    window.addEventListener("focus", load);
    return () => {
      alive = false;
      window.removeEventListener("focus", load);
    };
  }, []);
  return m;
}

type Pose = "idle" | "walk" | "fly" | "sleep";

/** Ảnh/animation của nhân vật cho từng tư thế (thiếu thì lùi về ảnh đứng yên, rồi logo). */
function pickSprite(m: ModelView | null, pose: Pose): { src: string; key: string } {
  if (m) {
    const pairs: [string | null | undefined, string][] =
      pose === "walk" ? [[m.walk, "walk"]]
      : pose === "fly" ? [[m.extra?.sk_fly, "sk_fly"]]
      : pose === "sleep" ? [[m.sleep, "sleep"]]
      : [];
    for (const [path, key] of pairs) if (path) return { src: assetUrl(path, m.rev), key };
    if (m.idlePng) return { src: assetUrl(m.idlePng, m.rev), key: "idle_png" };
  }
  return { src: pobiyIcon, key: "" };
}

interface Sprite {
  ref: React.RefObject<HTMLImageElement>;
  /** Đặt nhân vật: tâm (cx, cy), cạnh `size` px, xoay `rot` rad, lật `flip` (1/-1), tư thế `pose`. */
  set: (pose: Pose, cx: number, cy: number, size: number, rot?: number, flip?: 1 | -1, opacity?: number, scale?: number) => void;
}

function useSprite(m: ModelView | null): Sprite {
  const ref = useRef<HTMLImageElement>(null);
  const mm = useRef(m);
  mm.current = m;
  const set: Sprite["set"] = (pose, cx, cy, size, rot = 0, flip = 1, opacity = 1, scale = 1) => {
    const el = ref.current;
    if (!el) return;
    const model = mm.current;
    const { src, key } = pickSprite(model, pose);
    if (el.dataset.src !== src) {
      el.dataset.src = src;
      el.src = src;
    }
    const look = model && key ? lookOf(model, key) : null;
    const f = model ? facingFlip(model, flip) : flip;
    el.style.width = `${size}px`;
    el.style.opacity = String(opacity);
    el.style.transform =
      `translate(${cx - size / 2}px, ${cy}px) translateY(-50%) rotate(${rot}rad) scaleX(${f}) scale(${scale})` +
      (look ? ` rotate(${look.rotation}deg) scaleX(${look.flip ? -1 : 1})` : "");
  };
  return { ref, set };
}

/** Canvas tự co theo khung, chạy requestAnimationFrame, tự dừng khi cửa sổ bị ẩn. */
function useStage(draw: (c: Ctx, w: number, h: number, now: number, dt: number) => void, clear = true) {
  const ref = useRef<HTMLCanvasElement>(null);
  const fn = useRef(draw);
  fn.current = draw;
  useEffect(() => {
    const cv = ref.current;
    const ctx = cv?.getContext("2d");
    if (!cv || !ctx) return;
    let w = 0, h = 0, raf = 0, last = performance.now();
    const fit = () => {
      const r = cv.getBoundingClientRect();
      const d = window.devicePixelRatio || 1;
      w = r.width;
      h = r.height;
      cv.width = Math.max(1, Math.round(w * d));
      cv.height = Math.max(1, Math.round(h * d));
      ctx.setTransform(d, 0, 0, d, 0, 0);
    };
    const ro = new ResizeObserver(fit);
    ro.observe(cv);
    fit();
    const loop = (now: number) => {
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      if (w > 0 && !document.hidden) {
        if (clear) ctx.clearRect(0, 0, w, h);
        fn.current(ctx, w, h, now, dt);
      }
      raf = requestAnimationFrame(loop);
    };
    raf = requestAnimationFrame(loop);
    return () => {
      cancelAnimationFrame(raf);
      ro.disconnect();
    };
  }, [clear]);
  return ref;
}

function Stage({ canvas, sprite, tag, ratio }: { canvas: React.RefObject<HTMLCanvasElement>; sprite: Sprite; tag?: string; ratio?: string }) {
  return (
    <div className="stage" style={ratio ? { aspectRatio: ratio } : undefined}>
      <canvas ref={canvas} />
      <img ref={sprite.ref} className="stage-sprite" alt="" draggable={false} />
      {tag && <span className="stage-tag">{tag}</span>}
    </div>
  );
}

/* ---------- Vệt bay ---------- */

export function TrailDemo({ style, color, speedPct }: { style: number; color: number; speedPct: number }) {
  const st = useRef({ t: 0, pts: [] as { x: number; y: number; t: number }[], prev: style });
  const col = `#${color.toString(16).padStart(6, "0")}`;
  const model = useCurrentModel();
  const sp = useSprite(model);
  const ref = useStage((c, w, h, now, dt) => {
    const s = st.current;
    if (s.prev !== style) { s.pts = []; s.prev = style; }
    s.t += dt * (speedPct / 100) * 0.13;
    const pos = (u: number) => {
      const a = u * Math.PI * 2, ax = w * 0.36, ay = h * 0.36;
      const kind = Math.floor(s.t) % 3; // mỗi vòng đổi một kiểu: cung, sin, tròn
      if (kind === 0) return [w / 2 + ax * Math.sin(a), h / 2 + ay * 0.7 * Math.cos(a)];
      if (kind === 1) return [w / 2 + ax * Math.sin(a), h / 2 + ay * 0.55 * Math.sin(3 * a)];
      return [w / 2 + ay * 0.9 * Math.sin(a), h / 2 - ay * 0.9 * Math.cos(a)];
    };
    const u = s.t % 1;
    const [px, py] = pos(u);
    const [qx, qy] = pos((u + 0.996) % 1);
    s.pts.push({ x: px, y: py, t: now });
    while (s.pts.length && now - s.pts[0].t > 520) s.pts.shift();
    const age = (p: { t: number }) => Math.min(1, (now - p.t) / 520);
    if (style === 1) s.pts.forEach((p) => { const o = age(p); c.globalAlpha = 0.55 * (1 - o); c.fillStyle = col; c.beginPath(); c.arc(p.x, p.y, 10 + 16 * o, 0, 7); c.fill(); });
    if (style === 2) s.pts.forEach((p, i) => {
      if (i % 2) return;
      const o = age(p), k = p.x * 12.9 + p.y * 78.2, sx = p.x + Math.sin(k) * 14, sy = p.y + Math.cos(k) * 14, r = 5 * (1 - o) + 1;
      c.globalAlpha = 1 - o; c.fillStyle = col; c.beginPath();
      for (let j = 0; j < 8; j++) { const an = (j * Math.PI) / 4, rr = j % 2 ? r * 0.4 : r; c.lineTo(sx + Math.cos(an) * rr, sy + Math.sin(an) * rr); }
      c.fill();
    });
    if (style === 3) {
      c.lineCap = "round"; c.strokeStyle = col;
      for (let i = 1; i < s.pts.length; i++) { const o = age(s.pts[i]); c.globalAlpha = 0.9 * (1 - o); c.lineWidth = 9 * (1 - o) + 1; c.beginPath(); c.moveTo(s.pts[i - 1].x, s.pts[i - 1].y); c.lineTo(s.pts[i].x, s.pts[i].y); c.stroke(); }
    }
    c.globalAlpha = 1;
    const flip = px >= qx ? 1 : -1;
    sp.set("fly", px, py, Math.min(w, h) * 0.3, Math.max(-0.4, Math.min(0.4, Math.atan2(py - qy, px - qx) * 0.25)) * flip, flip as 1 | -1);
  });
  return <Stage canvas={ref} sprite={sp} tag="Xem thử" />;
}

/* ---------- Ném pet ---------- */

type ThrowMode = "idle" | "fly" | "bal" | "ret" | "stuck" | "done";
const SAY_IDLE = "Bấm một nút để xem pet phản ứng nhé!";

export function ThrowDemo({ stick }: { stick: boolean }) {
  const [msg, setMsg] = useState(SAY_IDLE);
  const S = useRef({ m: "idle" as ThrowMode, x: 0, y: 0, vx: 0, vy: 0, t: 0 });
  const dims = useRef({ w: 0, h: 0 });
  const say = (t: string) => setMsg(t);
  const model = useCurrentModel();
  const sp = useSprite(model);
  const ref = useStage((c, w, h, _now, dt) => {
    const s = S.current;
    dims.current = { w, h };
    const wall = w - 40, floor = h * 0.8, g = h * 2.2, cur = { x: w * 0.45, y: h * 0.5 }, home = { x: w * 0.18, y: floor };
    c.fillStyle = INK; c.fillRect(w - 24, 0, 24, h);
    c.fillStyle = "#FF8A24"; for (let i = 0; i < h; i += 18) c.fillRect(w - 24, i, 24, 3);
    c.fillStyle = "rgba(23,23,43,.22)"; c.fillRect(0, floor + 22, w - 24, h);
    c.save(); c.translate(cur.x - 9, cur.y - 10); c.scale(1.5, 1.5); c.fillStyle = "#fff"; c.strokeStyle = INK; c.lineWidth = 1.6; c.lineJoin = "round";
    c.beginPath(); c.moveTo(1, 1); c.lineTo(8, 18); c.lineTo(10.5, 10.5); c.lineTo(18, 8); c.closePath(); c.fill(); c.stroke(); c.restore();
    let rot = 0;
    s.t += dt;
    if (s.m === "idle") { s.x = home.x; s.y = home.y; }
    else if (s.m === "fly") {
      s.vy += g * dt; s.x += s.vx * dt; s.y += s.vy * dt; rot = s.t * 9;
      const hit = s.x >= wall || s.y >= floor || s.y <= 0;
      if (hit && stick) {
        s.x = Math.min(wall, s.x); s.y = Math.min(floor, Math.max(0, s.y)); s.m = "stuck"; s.t = 0;
        say("Chạm là dính! Pet bám luôn ở đó, không bay về nữa.");
      } else if (s.x >= wall) { s.x = wall; s.vx *= -0.6; }
      else if (s.y >= floor) { s.y = floor; s.vy *= -0.45; }
      if (s.m === "fly" && s.t > 0.9) { s.m = "bal"; s.t = 0; say("Không chạm gì: pet lấy thăng bằng…"); }
    } else if (s.m === "bal") {
      s.vx *= 0.9; s.vy *= 0.9; s.x += s.vx * dt; s.y += s.vy * dt; rot = Math.sin(s.t * 18) * 0.3;
      if (s.t > 0.5) { s.m = "ret"; s.t = 0; say("…rồi bay về chỗ con trỏ!"); }
    } else if (s.m === "ret") {
      s.x += (cur.x - s.x) * Math.min(1, dt * 4); s.y += (cur.y - s.y) * Math.min(1, dt * 4);
      if (Math.hypot(cur.x - s.x, cur.y - s.y) < 8) { s.m = "done"; s.t = 0; }
    } else if (s.m === "stuck") { if (s.t > 2.2) { s.m = "idle"; say(SAY_IDLE); } }
    else if (s.m === "done") { rot = Math.sin(s.t * 6) * 0.2; if (s.t > 1.6) { s.m = "idle"; say(SAY_IDLE); } }
    sp.set(s.m === "fly" || s.m === "bal" || s.m === "ret" ? "fly" : "idle", s.x, s.y, Math.min(w, h) * 0.32, rot);
  });
  const go = (wall: boolean) => {
    const { w, h } = dims.current;
    Object.assign(S.current, { m: "fly", x: w * 0.18, y: h * 0.8, t: 0, vx: wall ? w * 1.3 : w * 0.35, vy: wall ? -h * 0.25 : -h * 1.5 });
    say(wall ? "Vút…" : "Vút lên trời…");
  };
  return (
    <div className="demo-split">
      <Stage canvas={ref} sprite={sp} tag="Sân thử ném" />
      <div className="demo-side">
        <div className="demo-actions">
          <button className="btn btn-ico" onClick={() => go(true)}><Icon name="throw" size={15} />Ném vào tường</button>
          <button className="btn btn-ico" onClick={() => go(false)}><Icon name="fly" size={15} />Ném lên trời</button>
        </div>
        <p className="demo-say">{msg}</p>
      </div>
    </div>
  );
}

/* ---------- Giấc ngủ ---------- */

export function DayBar({ start, end, enabled }: { start: number; end: number; enabled: boolean }) {
  const N = "#2B2F6B", D = "#FFD66B";
  const p = (v: number) => `${((v / 24) * 100).toFixed(1)}%`;
  const bg = !enabled
    ? D
    : start > end
      ? `linear-gradient(90deg,${N} ${p(end)},${D} ${p(end)} ${p(start)},${N} ${p(start)})`
      : start === end
        ? D
        : `linear-gradient(90deg,${D} ${p(start)},${N} ${p(start)} ${p(end)},${D} ${p(end)})`;
  return (
    <div className="daybar" role="img" aria-label={`Ngủ từ ${start} giờ đến ${end} giờ`}>
      <div className="daybar-fill" style={{ background: bg }} />
      <div className="daybar-ticks"><span>0h</span><span>6h</span><span>12h</span><span>18h</span><span>24h</span></div>
    </div>
  );
}

/* ---------- Dịch chuyển: mờ đi ở A, nháy sáng, hiện ra ở B ---------- */

const FLASH_LIFE = 0.45;

/** Chấm sáng của các chớp còn sống (cùng công thức với Rust: skills/teleport.rs). */
function flashDots(list: { x: number; y: number; t0: number; to?: [number, number] }[], t: number, style: number, size: number) {
  const out: [number, number, number, number][] = [];
  if (style === 0) return out;
  for (const f of list) {
    const u = (t - f.t0) / FLASH_LIFE;
    if (u < 0 || u >= 1) continue;
    const fade = 1 - u;
    if (style === 3) {
      for (let i = 0; i < 14; i++) {
        const ang = f.x * 0.37 + f.y * 0.11 + i * 2.399963;
        const reach = size * (0.15 + 0.75 * u) * (0.55 + 0.45 * (Math.sin(i * 1.7) * 0.5 + 0.5));
        out.push([f.x + Math.cos(ang) * reach, f.y + Math.sin(ang) * reach, size * 0.045 * fade + 1, i % 2 ? fade * 0.6 : fade]);
      }
    } else {
      out.push([f.x, f.y, size * (0.1 + 0.5 * fade), 0.9 * fade]);
      for (let i = 0; i < 8; i++) {
        const ang = (i * Math.PI) / 4, reach = size * (0.25 + 0.7 * u);
        out.push([f.x + Math.cos(ang) * reach, f.y + Math.sin(ang) * reach, size * 0.07 * fade + 0.5, fade]);
      }
      if (style === 2 && f.to) {
        for (let i = 0; i <= 18; i++) {
          const k = i / 18;
          out.push([f.x + (f.to[0] - f.x) * k, f.y + (f.to[1] - f.y) * k, size * 0.09 * fade * (0.4 + 0.6 * k) + 0.5, fade * (0.35 + 0.65 * k)]);
        }
      }
    }
  }
  return out;
}

/** Xem thử hiệu ứng dịch chuyển: nhân vật mờ đi ở bên này, nháy sáng, hiện ra ở bên kia (rồi quay lại). */
export function TeleportDemo({ style, color }: { style: number; color: number }) {
  const model = useCurrentModel();
  const sp = useSprite(model);
  const col = `#${color.toString(16).padStart(6, "0")}`;
  const ref = useStage((c, w, h, now) => {
    const P = 3.0, OUT = 0.14, FADE = 0.18, HOLD = 0.6;
    const cyc = Math.floor(now / 1000 / P), t = (now / 1000) % P, ltr = cyc % 2 === 0;
    const size = Math.min(w, h) * 0.42;
    const A: [number, number] = [w * (ltr ? 0.2 : 0.8), h * 0.62], B: [number, number] = [w * (ltr ? 0.8 : 0.2), h * 0.42];
    const jump = HOLD + OUT;
    const flashes = [{ x: A[0], y: A[1], t0: HOLD, to: B }, { x: B[0], y: B[1], t0: jump }];
    for (const [x, y, r, a] of flashDots(flashes, t, style, size)) {
      c.globalAlpha = Math.max(0, Math.min(1, a));
      c.fillStyle = col;
      c.shadowColor = col;
      c.shadowBlur = r * 2;
      c.beginPath();
      c.arc(x, y, Math.max(0.5, r), 0, 7);
      c.fill();
    }
    c.globalAlpha = 1;
    c.shadowBlur = 0;
    if (t < HOLD) sp.set("idle", A[0], A[1], size, 0, ltr ? 1 : -1);
    else if (t < jump) {
      const k = (t - HOLD) / OUT;
      sp.set("idle", A[0], A[1], size, 0, ltr ? 1 : -1, 1 - k, 1 - 0.65 * k);
    } else {
      const k = Math.min(1, (t - jump) / FADE);
      sp.set("idle", B[0], B[1], size, 0, ltr ? 1 : -1, k, 0.35 + 0.65 * k);
    }
  });
  return <Stage canvas={ref} sprite={sp} />;
}