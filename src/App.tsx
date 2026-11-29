import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

// Physics + hành vi + di chuyển cửa sổ chạy hoàn toàn trong Rust (src-tauri/src/lib.rs).
// Frontend chỉ: hiển thị animation, xoay theo mặt bám, báo Rust khi bắt đầu/kết thúc kéo.

type Surface = "floor" | "left" | "right" | "ceiling" | null;
type Anim = "idle" | "roll" | "walk" | "swing" | "puzzled" | "angry";

// ====== Cấu hình animation ======
const IDLE_SHEET = "/idle_sheet.png";
const IDLE_FRAMES = 18;
const IDLE_ASPECT = 256 / 331; // rộng / cao của 1 frame
const IDLE_FRAME_MS = 80;
const BLINK_MIN_MS = 4000; // chờ ngẫu nhiên giữa 2 lần chớp
const BLINK_MAX_MS = 10000;

const WALK_SHEET = "/walk_sheet.png";
const WALK_FRAMES = 16;
const WALK_ASPECT = 256 / 331;
const WALK_FRAME_MS = 60;

const ROLL_GIF = "/roll.gif";
const PUZZLED_GIF = "/puzzled.gif";
const ANGRY_GIF = "/angry.gif";
// ================================

// Góc xoay hình theo mặt đang bám (chân luôn hướng vào mặt bám)
const SURFACE_ROTATION: Record<NonNullable<Surface>, number> = {
  floor: 0,
  left: 90,
  right: -90,
  ceiling: 180,
};

const rand = (a: number, b: number) => a + Math.random() * (b - a);

/** Hiển thị 1 frame của sprite sheet nằm ngang. */
function SheetFrame(props: { src: string; frames: number; aspect: number; frame: number }) {
  const { src, frames, aspect, frame } = props;
  return (
    <div
      className="idle-frame"
      style={{
        aspectRatio: String(aspect),
        backgroundImage: `url(${src})`,
        backgroundSize: `${frames * 100}% 100%`,
        backgroundPosition: `${(frame / (frames - 1)) * 100}% 0`,
      }}
    />
  );
}

/** Frame 0 (mở mắt) đứng yên 4–10s ngẫu nhiên, rồi chớp 1 lần, lặp lại. */
function IdleSprite() {
  const [frame, setFrame] = useState(0);

  useEffect(() => {
    let timer: number | undefined;

    const waitThenBlink = () => {
      setFrame(0);
      timer = window.setTimeout(playBlink, rand(BLINK_MIN_MS, BLINK_MAX_MS));
    };

    const playBlink = () => {
      let i = 1;
      setFrame(i);
      const tick = () => {
        i += 1;
        if (i >= IDLE_FRAMES) {
          waitThenBlink();
        } else {
          setFrame(i);
          timer = window.setTimeout(tick, IDLE_FRAME_MS);
        }
      };
      timer = window.setTimeout(tick, IDLE_FRAME_MS);
    };

    waitThenBlink();
    return () => window.clearTimeout(timer);
  }, []);

  return <SheetFrame src={IDLE_SHEET} frames={IDLE_FRAMES} aspect={IDLE_ASPECT} frame={frame} />;
}

/** Chạy vòng lặp liên tục trong lúc pet đi bộ. */
function WalkSprite() {
  const [frame, setFrame] = useState(0);

  useEffect(() => {
    const t = window.setInterval(() => setFrame((f) => (f + 1) % WALK_FRAMES), WALK_FRAME_MS);
    return () => window.clearInterval(t);
  }, []);

  return <SheetFrame src={WALK_SHEET} frames={WALK_FRAMES} aspect={WALK_ASPECT} frame={frame} />;
}

export default function App() {
  const [dragging, setDragging] = useState(false);
  const [surface, setSurface] = useState<Surface>(null);
  const [anim, setAnim] = useState<Anim>("idle");
  const startP = useRef<Promise<unknown>>(Promise.resolve());

  // Nạp trước ảnh để lúc đổi trạng thái không bị chớp trắng
  useEffect(() => {
    [ROLL_GIF, PUZZLED_GIF, ANGRY_GIF, IDLE_SHEET, WALK_SHEET].forEach((src) => {
      new Image().src = src;
    });
  }, []);

  useEffect(() => {
    let cancelled = false;
    const unlistens: Array<() => void> = [];
    (async () => {
      const u1 = await listen<Surface>("pet-surface", (e) => setSurface(e.payload));
      const u2 = await listen<Anim>("pet-anim", (e) => setAnim(e.payload));
      if (cancelled) {
        u1();
        u2();
        return;
      }
      unlistens.push(u1, u2);
      await invoke("pet_ready").catch((e) => console.error("pet_ready lỗi", e));
    })();
    return () => {
      cancelled = true;
      unlistens.forEach((u) => u());
    };
  }, []);

  const onPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    setDragging(true);
    setAnim("idle");
    startP.current = invoke("drag_start").catch(() => {});
  };

  const onPointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragging) return;
    setDragging(false);
    setAnim("roll"); // đổi ngay khi buông, không chờ Rust phản hồi
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
    // đợi drag_start xong để 2 lệnh không bị đảo thứ tự
    startP.current = startP.current.then(() => invoke("drag_end")).catch(() => {});
  };

  return (
    <div
      className={`pet${dragging ? " dragging" : ""}`}
      onPointerDown={onPointerDown}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerUp}
    >
      <div
        className={`sprite${anim === "puzzled" || anim === "angry" ? " breaking" : ""}`}
        style={{
          transform: `rotate(${anim === "swing" ? 180 : anim === "puzzled" || anim === "angry" ? 0 : SURFACE_ROTATION[surface ?? "floor"]}deg)`,
        }}
      >
        {anim === "idle" && <IdleSprite />}
        {(anim === "walk" || anim === "swing") && <WalkSprite />}
        {anim === "roll" && <img src={ROLL_GIF} alt="POBIY" draggable={false} />}
        {anim === "puzzled" && <img src={PUZZLED_GIF} alt="POBIY ngạc nhiên" draggable={false} />}
        {anim === "angry" && <img src={ANGRY_GIF} alt="POBIY tức giận" draggable={false} />}
      </div>
    </div>
  );
}
