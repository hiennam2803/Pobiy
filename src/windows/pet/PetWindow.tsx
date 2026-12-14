import { SleepFxLayer, fxStyleOf } from "../../components/SleepFx";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  assetUrl,
  facingFlip,
  flyAngle,
  lookOf,
  lookTransform,
  nearestAngle,
  percentOf,
  SURFACE_ROTATION,
  swingFacing,
  swingRotation,
  type FlyPose,
  type IdleAction,
  type ModelView,
} from "../../lib/models";

// Physics + hành vi + di chuyển cửa sổ chạy hoàn toàn trong Rust (src-tauri/src/lib.rs).
// Frontend chỉ: hiển thị animation của model đang chọn (PNG/GIF do người chơi thả vào, xem
// src-tauri/src/models.rs), xoay theo mặt bám, báo Rust khi bắt đầu/kết thúc kéo.

type Surface = "floor" | "left" | "right" | "ceiling" | null;
type Anim = "idle" | "roll" | "walk" | "swing" | "fly" | "puzzled" | "angry" | "scare" | "dizzy" | "drowsy" | "sleep";

const rand = (a: number, b: number) => a + Math.random() * (b - a);

// Mỗi lần chạy GIF idle dùng URL mới để GIF luôn bắt đầu từ frame đầu và chạy đúng 1 vòng.
let playNonce = 0;

/** CSS transform xoay/lật riêng của ảnh `key` ("idle_png", "walk", "wave", "idle_2"...). */
const tfOf = (m: ModelView, key: string) => lookTransform(lookOf(m, key));

/** Ảnh căn đáy – giữa cửa sổ (CSS `.sprite img`) nên chân luôn chạm sàn/mặt bám. */
function Pic(props: { src: string; percent: number; alt: string; tf?: string }) {
  return (
    <img
      src={props.src}
      alt={props.alt}
      draggable={false}
      // giải mã đồng bộ: ảnh mới hiện đủ ngay cùng lúc ảnh cũ mất, không có khung hình trống (nháy) ở giữa
      decoding="sync"
      style={{ width: `${props.percent}%`, height: `${props.percent}%`, transform: props.tf }}
    />
  );
}

/** PNG đứng yên (bắt buộc có; cũng là hình dự phòng khi thiếu GIF). */
function Still({ model }: { model: ModelView }) {
  if (!model.idlePng) return null;
  return (
    <Pic
      src={assetUrl(model.idlePng, model.rev)}
      percent={percentOf(model, model.scaleIdle)}
      alt="POBIY"
      tf={tfOf(model, "idle_png")}
    />
  );
}

/** GIF của một animation; thiếu GIF thì rơi về PNG đứng yên. */
function AnimPic(props: { model: ModelView; path: string | null; scale: number; alt: string; lookKey: string }) {
  const { model, path, scale, alt, lookKey } = props;
  if (!path) return <Still model={model} />;
  return <Pic src={assetUrl(path, model.rev)} percent={percentOf(model, scale)} alt={alt} tf={tfOf(model, lookKey)} />;
}

/** Các khung đã ghép đủ của một GIF (đã gộp disposal/delta) kèm thời lượng từng khung; dùng để đo và để phát ngược. */
interface GifFrames {
  frames: ImageBitmap[];
  durs: number[]; // ms mỗi khung
  totalMs: number;
}
const GIF_MAX_FRAMES = 300;
const gifPromises = new Map<string, Promise<GifFrames | null>>();
const gifResolved = new Map<string, GifFrames | null>();

/**
 * Giải mã GIF bằng ImageDecoder của WebView (đúng tốc độ trình duyệt phát). Cache theo URL, chỉ giữ GIF mới nhất.
 * Trả `null` nếu WebView không có ImageDecoder, GIF quá nhiều khung hoặc lỗi (khi đó phát thường, không đảo được).
 */
function loadGifFrames(url: string): Promise<GifFrames | null> {
  const cached = gifPromises.get(url);
  if (cached) return cached;
  for (const [u, p] of gifPromises) {
    if (u === url) continue;
    void p.then((g) => g?.frames.forEach((fr) => fr.close()));
    gifPromises.delete(u);
    gifResolved.delete(u);
  }
  const p = (async (): Promise<GifFrames | null> => {
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const ID = (window as any).ImageDecoder;
    if (!ID) return null;
    try {
      const res = await fetch(url);
      const decoder = new ID({ data: await res.arrayBuffer(), type: "image/gif" });
      await decoder.tracks.ready;
      const n: number = decoder.tracks.selectedTrack.frameCount;
      if (!(n > 0) || n > GIF_MAX_FRAMES) return null;
      const frames: ImageBitmap[] = [];
      const durs: number[] = [];
      for (let i = 0; i < n; i++) {
        const { image } = await decoder.decode({ frameIndex: i });
        frames.push(await createImageBitmap(image));
        durs.push(Math.max(1, (image.duration ?? 0) / 1000));
        image.close();
      }
      decoder.close();
      const totalMs = Math.round(durs.reduce((a, b) => a + b, 0));
      return totalMs > 0 ? { frames, durs, totalMs } : null;
    } catch {
      return null;
    }
  })();
  gifPromises.set(url, p);
  void p.then((g) => gifResolved.set(url, g));
  return p;
}

/** Độ dài MỘT vòng GIF đúng như trình duyệt phát (ms); `null` nếu không đo được. */
async function measureGifMs(url: string): Promise<number | null> {
  return (await loadGifFrames(url))?.totalMs ?? null;
}

/**
 * GIF phát NGƯỢC đúng một lần (khung cuối → khung đầu) trên canvas: dùng cho ảnh Dịch chuyển ở chỗ hiện ra.
 * Không đảo được (WebView thiếu ImageDecoder…) thì phát GIF bình thường.
 */
function ReverseAnim(props: { src: string; percent: number; alt: string; tf?: string }) {
  const { src, percent, alt, tf } = props;
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [gif, setGif] = useState<GifFrames | null | undefined>(() => gifResolved.get(src));

  useEffect(() => {
    let cancelled = false;
    void loadGifFrames(src).then((g) => {
      if (!cancelled) setGif(g);
    });
    return () => {
      cancelled = true;
    };
  }, [src]);

  useLayoutEffect(() => {
    const canvas = canvasRef.current;
    if (!gif || !canvas) return;
    const { frames, durs } = gif;
    const n = frames.length;
    canvas.width = frames[0].width;
    canvas.height = frames[0].height;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    // thời điểm bắt đầu của từng khung khi chạy ngược (j = 0 là khung cuối của GIF)
    const starts: number[] = [];
    let end = 0;
    for (let k = n - 1; k >= 0; k--) {
      starts.push(end);
      end += durs[k];
    }
    const t0 = performance.now();
    let raf = 0;
    let shown = -1;
    const tick = () => {
      const el = performance.now() - t0;
      let j = 0;
      while (j + 1 < n && starts[j + 1] <= el) j++;
      if (j !== shown) {
        ctx.clearRect(0, 0, canvas.width, canvas.height);
        ctx.drawImage(frames[n - 1 - j], 0, 0);
        shown = j;
      }
      if (el < end) raf = requestAnimationFrame(tick);
    };
    tick();
    return () => cancelAnimationFrame(raf);
  }, [gif]);

  const style = { width: `${percent}%`, height: `${percent}%`, transform: tf };
  if (gif === null) return <img src={src} alt={alt} draggable={false} decoding="sync" style={style} />;
  return <canvas ref={canvasRef} aria-label={alt} style={style} />;
}

/** Sau chừng này (ms), GIF lặp mãi (ngủ/buồn ngủ) được đóng băng thành 1 khung hình. */
const FREEZE_MS = 6000;

/**
 * GIF lặp vô tận (buồn ngủ/ngủ): chạy FREEZE_MS rồi chụp khung đang hiện vào canvas và gỡ ảnh động,
 * để WebView ngừng giải mã/vẽ lại liên tục suốt đêm (tiết kiệm CPU/GPU). Chụp lỗi thì cứ để GIF chạy.
 */
function FrozenAnim(props: { model: ModelView; path: string | null; scale: number; alt: string; lookKey: string }) {
  const { model, path, scale, alt, lookKey } = props;
  const imgRef = useRef<HTMLImageElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [frame, setFrame] = useState<ImageBitmap | null>(null);
  const src = path ? assetUrl(path, model.rev) : null;

  useEffect(() => {
    setFrame(null);
    if (!src) return;
    let cancelled = false;
    const timer = window.setTimeout(async () => {
      const img = imgRef.current;
      if (!img || !img.complete || img.naturalWidth === 0) return;
      try {
        const bmp = await createImageBitmap(img);
        if (cancelled) bmp.close();
        else setFrame(bmp);
      } catch {
        /* giữ GIF chạy */
      }
    }, FREEZE_MS);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [src]);

  useLayoutEffect(() => {
    const canvas = canvasRef.current;
    if (!frame || !canvas) return;
    canvas.width = frame.width;
    canvas.height = frame.height;
    canvas.getContext("2d")?.drawImage(frame, 0, 0);
    return () => frame.close();
  }, [frame]);

  if (!src) return <Still model={model} />;
  const percent = percentOf(model, scale);
  const style = { width: `${percent}%`, height: `${percent}%`, transform: tfOf(model, lookKey) };
  return frame ? (
    <canvas ref={canvasRef} style={style} aria-label={alt} />
  ) : (
    <img ref={imgRef} src={src} alt={alt} draggable={false} decoding="sync" style={style} />
  );
}

/**
 * Đứng yên bằng PNG; hết thời gian chờ [min, max] giây thì Rust chọn `idle_N.gif` kế tiếp
 * (không lặp liền kề, túi xáo nếu bật) và giữ pet đứng yên đúng 1 vòng GIF, rồi quay về PNG.
 * Rust trả `null` khi pet chưa đứng yên được (đang đi, bị kéo...) thì chờ lượt sau.
 * Model chưa có `idle_N.gif` nào thì chỉ đứng yên với PNG.
 */
function IdleSprite({ model }: { model: ModelView }) {
  const [playing, setPlaying] = useState<{ url: string; scale: number; n: number } | null>(null);
  const latest = useRef(model);
  latest.current = model;
  const count = model.idleGifs.length;

  useEffect(() => {
    setPlaying(null);
    if (count === 0) return;
    let cancelled = false;
    let timer: number | undefined;

    const wait = () => {
      if (cancelled) return;
      setPlaying(null);
      const lo = latest.current.idleWaitMinS * 1000;
      const hi = Math.max(latest.current.idleWaitMaxS * 1000, lo);
      timer = window.setTimeout(() => void play(), rand(lo, hi));
    };

    const play = async () => {
      try {
        const action = await invoke<IdleAction | null>("next_idle_action");
        if (cancelled) return;
        const m = latest.current;
        const path = action ? m.idleGifs[action.number - 1] : undefined;
        if (!action || !path) {
          wait();
          return;
        }
        const url = `${assetUrl(path, m.rev)}&n=${++playNonce}`;
        // Giải mã trước để GIF hiện ra là chạy ngay từ frame đầu, không chớp trắng.
        const img = new Image();
        img.src = url;
        await img.decode().catch(() => {});
        if (cancelled) return;
        setPlaying({ url, scale: m.idleGifScales[action.number - 1] ?? 1, n: action.number });
        timer = window.setTimeout(wait, action.durationMs);
      } catch (e) {
        console.error("next_idle_action lỗi", e);
        wait();
      }
    };

    wait();
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [model.id, model.rev, count, model.idleWaitMinS, model.idleWaitMaxS, model.shuffle]);

  if (playing) {
    return <Pic src={playing.url} percent={percentOf(model, playing.scale)} alt="POBIY" tf={tfOf(model, `idle_${playing.n}`)} />;
  }
  return <Still model={model} />;
}

/** Số vòng GIF buồn ngủ phát trước khi chuyển sang ảnh ngủ. */
const DROWSY_LOOPS = 2;

/**
 * Buồn ngủ → ngủ: phát `drowsy.gif` đúng DROWSY_LOOPS vòng (thời lượng một vòng do Rust đọc từ file GIF)
 * rồi chuyển sang ảnh Ngủ (đóng băng sau FREEZE_MS như ngủ thường), không dừng lại ở khung hình của buồn ngủ.
 * Model không có drowsy.gif thì vào thẳng ảnh Ngủ. `onAsleep` báo khi đã sang ảnh ngủ (để hiện chữ Z z z).
 */
function DrowsySprite({ model, onAsleep }: { model: ModelView; onAsleep: (asleep: boolean) => void }) {
  const [phase, setPhase] = useState<"drowsy" | "sleep">(model.drowsy ? "drowsy" : "sleep");
  const [drowsyUrl, setDrowsyUrl] = useState<string | null>(null);
  const onAsleepRef = useRef(onAsleep);
  onAsleepRef.current = onAsleep;
  const drowsyPath = model.drowsy;

  // rời khỏi buồn ngủ (được chạm...) thì xóa cờ, lần buồn ngủ sau không hiện chữ Z z z sớm
  useEffect(() => () => onAsleepRef.current(false), []);

  useEffect(() => {
    let cancelled = false;
    let timer: number | undefined;
    setDrowsyUrl(null);
    if (!drowsyPath) {
      setPhase("sleep");
      onAsleepRef.current(true);
      return;
    }
    setPhase("drowsy");
    onAsleepRef.current(false);
    (async () => {
      const ms = await invoke<number | null>("pet_drowsy_ms").catch(() => null);
      if (cancelled) return;
      // URL mới mỗi lần + giải mã trước: GIF luôn bắt đầu từ frame đầu nên đếm đủ số vòng
      const url = `${assetUrl(drowsyPath, model.rev)}&n=${++playNonce}`;
      const img = new Image();
      img.src = url;
      await img.decode().catch(() => {});
      if (cancelled) return;
      setDrowsyUrl(url);
      timer = window.setTimeout(
        () => {
          setPhase("sleep");
          onAsleepRef.current(true);
        },
        (ms ?? 2000) * DROWSY_LOOPS,
      );
    })();
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [drowsyPath, model.rev]);

  if (phase === "sleep") {
    return <FrozenAnim model={model} path={model.sleep} scale={model.scaleSleep} alt="POBIY ngủ" lookKey="sleep" />;
  }
  if (!drowsyUrl) return <Still model={model} />; // đang nạp: giữ ảnh đứng yên thay vì nháy trống
  return <Pic src={drowsyUrl} percent={percentOf(model, model.scaleDrowsy)} alt="POBIY buồn ngủ" tf={tfOf(model, "drowsy")} />;
}

export default function App() {
  const [dragging, setDragging] = useState(false);
  const [surface, setSurface] = useState<Surface>(null);
  const [anim, setAnim] = useState<Anim>("idle");
  // Hướng nhìn khi đi bộ (+1 phải / -1 trái, theo hệ trục sprite; Rust gửi qua "pet-facing").
  // Chỉ model kiểu "mặt bên" mới lật ảnh theo đây; đứng yên thì giữ hướng cuối cùng.
  const [facing, setFacing] = useState<1 | -1>(1);
  // Hướng đu dây trên MÀN HÌNH (+1 phải / -1 trái; Rust gửi qua "pet-swing-dir" theo vận tốc ngang).
  // Chỉ model có góc nhìn "mặt bên" mới lật ảnh theo đây (cùng thiết lập với đi bộ); dây thả thẳng từ trần thì giữ hướng nhìn lúc bắt đầu.
  const [swingDir, setSwingDir] = useState<1 | -1>(1);
  // Đang bay: góc xoay theo đường cong bay + hướng nhìn (Rust gửi qua "pet-fly" mỗi khi góc đổi đủ nhiều).
  const [fly, setFly] = useState<FlyPose>({ side: 0, lean: 0, dir: 1 });
  // Chỉ lúc cất cánh / hạ cánh mới cho `rotate` chuyển từ từ (từ mặt đang bám sang góc bay và ngược lại)
  const [easing, setEasing] = useState(false);
  // Dịch chuyển: "out" = mờ đi/thu nhỏ ở điểm xuất phát, "in" = hiện lại ở điểm đến (ms = thời gian chuyển)
  const [tele, setTele] = useState<{ phase: "out" | "in"; ms: number; artMs?: number | null } | null>(null);
  // Ảnh Dịch chuyển đã phát xong đúng một vòng trong pha hiện tại (không phát lặp cho đủ thời gian của pha)
  const [teleArtDone, setTeleArtDone] = useState(false);
  const teleArtTimer = useRef<number | undefined>(undefined);
  const teleTimer = useRef<number | undefined>(undefined);
  const [teleSeq, setTeleSeq] = useState(0); // đổi mỗi pha để ảnh Dịch chuyển phát lại từ đầu
  const prevAnim = useRef<Anim>("idle");
  const easeTimer = useRef(0);
  // Góc xoay đang áp lên sprite (độ). Mọi lần đổi góc chọn góc tương đương gần góc cũ nhất để xoay đường ngắn nhất.
  const rotRef = useRef(0);
  const [model, setModel] = useState<ModelView | null>(null);
  const teleSprite = !!tele && !!model?.extra?.sk_teleport;
  // Ảnh đang chạy, hoặc (pha "out") đã chạy xong và nhân vật còn ẩn chờ nhảy → không hiện ảnh đứng yên chen vào
  const teleBusy = teleSprite && (!teleArtDone || tele?.phase === "out");
  // Buồn ngủ đã phát đủ vòng và chuyển sang ảnh ngủ (để hiện chữ Z z z giống lúc ngủ)
  const [drowsyAsleep, setDrowsyAsleep] = useState(false);
  const startP = useRef<Promise<unknown>>(Promise.resolve());
  // Đang bị cầm: Rust gửi "idle" lúc drag_start, ta đổi thành "scare" (nếu model có scare.gif).
  // Cầm rồi quay vòng tròn: Rust gửi "dizzy" → chóng mặt; ngừng quay thì Rust gửi lại "idle" → về sợ hãi.
  const draggingRef = useRef(false);
  // Bấm (không kéo) → phản ứng: ngạc nhiên; bấm dồn dập ≥ 3 lần → tức giận.
  const press = useRef<{ x: number; y: number; timer: number; started: boolean } | null>(null);
  const clicks = useRef({ n: 0, last: 0 });
  const reactionTimer = useRef<number | undefined>(undefined);
  const reactionSeq = useRef(0); // đánh số lượt phát để bỏ lượt cũ còn đang giải mã dở
  const [reaction, setReaction] = useState<{ kind: "puzzled" | "angry"; url: string } | null>(null);
  // Lời chào (vẫy tay / nhảy cẫng) do Rust quyết định thời điểm; chỉ hiện khi anim = idle.
  const [greeting, setGreeting] = useState<{ url: string; scale: number; key: string } | null>(null);
  const greetTimer = useRef<number | undefined>(undefined);
  const greetRef = useRef<(a: IdleAction) => void>(() => {});
  const startleRef = useRef<(ms: number) => void>(() => {});
  const modelRef = useRef<ModelView | null>(null);
  modelRef.current = model;
  // Đo một vòng ảnh Dịch chuyển thật rồi báo Rust: pha mờ đi / hiện lại dài đúng một vòng, GIF không bị lặp 2-3 lần
  const teleArtPath = model?.extra?.sk_teleport ?? null;
  useEffect(() => {
    if (!model || !teleArtPath) {
      void invoke("pet_set_tele_art_ms", { ms: 0 }).catch(() => {});
      return;
    }
    let cancelled = false;
    void measureGifMs(assetUrl(teleArtPath, model.rev)).then((ms) => {
      if (!cancelled) void invoke("pet_set_tele_art_ms", { ms: ms ?? 0 }).catch(() => {});
    });
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [model?.id, model?.rev, teleArtPath]);
  const animRef = useRef<Anim>("idle");
  animRef.current = anim;
  const dizzySeq = useRef(0); // đánh số lượt chóng mặt sau khi lăn để bỏ lượt cũ
  const heldAnim = (): Anim => (modelRef.current?.scare ? "scare" : "idle");

  const clearGreeting = () => {
    window.clearTimeout(greetTimer.current);
    setGreeting(null);
  };
  greetRef.current = async (a) => {
    const m = modelRef.current;
    const path = a.extra ? m?.extra?.[a.extra] : undefined;
    if (!m || !a.extra || !path || draggingRef.current) return;
    const url = `${assetUrl(path, m.rev)}&n=${++playNonce}`;
    // Giải mã trước để GIF chạy từ frame đầu, không chớp trắng (giống IdleSprite).
    const img = new Image();
    img.src = url;
    await img.decode().catch(() => {});
    if (draggingRef.current) return;
    window.clearTimeout(greetTimer.current);
    setGreeting({ url, scale: modelRef.current?.extraScales?.[a.extra] ?? 1, key: a.extra });
    greetTimer.current = window.setTimeout(() => setGreeting(null), a.durationMs);
  };

  // Nạp trước VÀ giải mã sẵn ảnh của model để lúc đổi trạng thái không bị nháy. Phải giữ tham chiếu
  // (preloaded) để ảnh đã nạp không bị dọn khỏi bộ nhớ đệm trước khi dùng tới.
  const preloaded = useRef<HTMLImageElement[]>([]);
  useEffect(() => {
    if (!model) return;
    const imgs = [
      model.idlePng,
      model.walk,
      model.roll,
      model.puzzled,
      model.angry,
      model.scare,
      model.drowsy,
      model.sleep,
      ...Object.values(model.extra ?? {}),
    ]
      .filter((path): path is string => !!path)
      .map((path) => {
        const img = new Image();
        img.src = assetUrl(path, model.rev);
        void img.decode().catch(() => {});
        return img;
      });
    preloaded.current = imgs;
    return () => {
      preloaded.current = [];
    };
  }, [model]);

  useEffect(() => {
    let cancelled = false;
    const unlistens: Array<() => void> = [];
    const loadModel = () =>
      invoke<ModelView | null>("get_current_model")
        .then((m) => {
          if (!cancelled) setModel(m);
        })
        .catch((e) => console.error("get_current_model lỗi", e));
    (async () => {
      const u1 = await listen<Surface>("pet-surface", (e) => {
        setSurface(e.payload);
        // đợi ảnh bám mới được vẽ xong (2 khung hình) rồi mới báo Rust dời cửa sổ về sát mép, để ảnh và cửa sổ đổi cùng lúc
        requestAnimationFrame(() => requestAnimationFrame(() => void invoke("pet_snap_ready").catch(() => {})));
      });
      const u2 = await listen<Anim>("pet-anim", (e) => {
        const seq = ++dizzySeq.current; // mọi sự kiện mới đều huỷ lượt chóng mặt đang chờ
        // Lăn xong (Rust báo idle): phát Chóng mặt đúng một vòng rồi mới về idle.
        if (e.payload === "idle" && animRef.current === "roll" && !draggingRef.current && modelRef.current?.extra?.dizzy) {
          animRef.current = "dizzy";
          setAnim("dizzy");
          clearGreeting();
          invoke<number | null>("pet_dizzy_ms")
            .catch(() => null)
            .then((ms) => {
              const finish = () => {
                if (seq !== dizzySeq.current || draggingRef.current) return;
                setAnim((a) => (a === "dizzy" ? "idle" : a));
              };
              if (!ms) finish();
              else window.setTimeout(finish, ms);
            });
          return;
        }
        if (e.payload !== "idle") clearGreeting(); // đổi sang animation khác thì thôi chào
        if (e.payload === "dizzy") {
          // Chóng mặt chỉ có nghĩa khi đang bị cầm (sự kiện đến muộn sau khi buông thì bỏ).
          // Model không có dizzy.gif thì giữ nguyên ảnh đang bị cầm (sợ hãi).
          if (draggingRef.current) setAnim(modelRef.current?.extra?.dizzy ? "dizzy" : heldAnim());
          return;
        }
        setAnim(draggingRef.current && e.payload === "idle" ? heldAnim() : e.payload);
      });
      // Cài đặt đổi model/thông số → cập nhật ngay, không cần khởi động lại
      const uTele = await listen<{ phase: "out" | "in"; ms: number; artMs?: number | null }>("pet-teleport", (e) => {
        window.clearTimeout(teleTimer.current);
        window.clearTimeout(teleArtTimer.current);
        setTele(e.payload);
        setTeleSeq((n) => n + 1);
        // GIF lặp vô tận theo mặc định: đủ một vòng thì gỡ ảnh, không để nó phát lại khi pha còn dài hơn ảnh
        setTeleArtDone(false);
        if (e.payload.artMs) {
          teleArtTimer.current = window.setTimeout(() => setTeleArtDone(true), e.payload.artMs);
        }
        // hiện xong thì bỏ trạng thái; "out" mà không có "in" theo sau (bị huỷ giữa chừng) thì tự hiện lại
        teleTimer.current = window.setTimeout(() => setTele(null), e.payload.ms + (e.payload.phase === "out" ? 500 : 60));
      });
      unlistens.push(uTele);
      const u3 = await listen("models-changed", () => void loadModel());
      const u4 = await listen<IdleAction>("pet-greet", (e) => void greetRef.current(e.payload));
      const u5 = await listen<number>("pet-startle", (e) => startleRef.current(e.payload));
      const u6 = await listen<number>("pet-facing", (e) => setFacing(e.payload < 0 ? -1 : 1));
      const u7 = await listen<number>("pet-swing-dir", (e) => setSwingDir(e.payload < 0 ? -1 : 1));
      const u8 = await listen<FlyPose>("pet-fly", (e) => setFly(e.payload));
      const u9 = await listen<number>("pet-flight-bump", (e) => {
        const seq = ++dizzySeq.current;
        if (draggingRef.current) return;
        if (!modelRef.current?.extra?.dizzy) return;
        clearGreeting();
        setAnim("dizzy");
        window.setTimeout(() => {
          if (seq === dizzySeq.current && !draggingRef.current) setAnim("idle");
        }, e.payload);
      });
      if (cancelled) {
        u1();
        u2();
        u3();
        u4();
        u5();
        u6();
        u7();
        u8();
        u9();
        return;
      }
      unlistens.push(u1, u2, u3, u4, u5, u6, u7, u8, u9);
      await loadModel();
      await invoke("pet_ready").catch((e) => console.error("pet_ready lỗi", e));
    })();
    return () => {
      cancelled = true;
      window.clearTimeout(greetTimer.current);
      unlistens.forEach((u) => u());
    };
  }, []);

  // Vào / ra khỏi chuyến bay: cho góc xoay chuyển từ từ một chút (cất cánh, hạ cánh nhẹ nhàng, không giật góc)
  useEffect(() => {
    const was = prevAnim.current;
    prevAnim.current = anim;
    if ((was === "fly") === (anim === "fly")) return;
    window.clearTimeout(easeTimer.current);
    setEasing(true);
    easeTimer.current = window.setTimeout(() => setEasing(false), 320);
  }, [anim]);

  const clearReaction = () => {
    reactionSeq.current++; // huỷ cả lượt phát đang giải mã dở
    window.clearTimeout(reactionTimer.current);
    setReaction(null);
  };

  /**
   * Phát phản ứng (ngạc nhiên / tức giận) đúng MỘT vòng GIF rồi quay về: `ms` là thời lượng thật của file GIF
   * do Rust đọc, không phải số cố định (số cố định dài hơn GIF thì GIF lặp thêm một đoạn lẻ). URL mới mỗi lần
   * + giải mã trước để GIF luôn chạy từ frame đầu, không chớp trắng (giống IdleSprite).
   */
  const playReaction = async (kind: "puzzled" | "angry", ms: number) => {
    const m = modelRef.current;
    const path = kind === "angry" ? m?.angry : m?.puzzled;
    if (!m || !path || draggingRef.current) return;
    const seq = ++reactionSeq.current;
    const url = `${assetUrl(path, m.rev)}&n=${++playNonce}`;
    const img = new Image();
    img.src = url;
    await img.decode().catch(() => {});
    if (seq !== reactionSeq.current || draggingRef.current) return;
    window.clearTimeout(reactionTimer.current);
    clearGreeting();
    setReaction({ kind, url });
    reactionTimer.current = window.setTimeout(() => setReaction(null), ms);
  };

  const beginDrag = () => {
    const p = press.current;
    if (!p || p.started) return;
    p.started = true;
    window.clearTimeout(p.timer);
    clearReaction();
    clearGreeting();
    draggingRef.current = true;
    setDragging(true);
    setAnim(heldAnim());
    startP.current = invoke("drag_start").catch(() => {});
  };

  const poke = () => {
    const m = modelRef.current;
    const now = Date.now();
    const c = clicks.current;
    c.n = now - c.last < 1200 ? c.n + 1 : 1;
    c.last = now;
    const angry = c.n >= 3;
    if (angry) c.n = 0;
    const kind = angry ? "angry" : "puzzled";
    if (!m) return;
    // Luôn báo Rust cả khi model không có GIF phản ứng: bấm vào pet đang ngủ vẫn phải đánh thức nó.
    // Rust trả thời lượng một vòng GIF; trả null = đang nghỉ giữa các phản ứng (hoặc đang bận) → không phát.
    invoke<number | null>("pet_poke", { angry })
      .then((ms) => {
        if (ms != null) void playReaction(kind, ms);
      })
      .catch(() => {});
  };

  // Chuột lao nhanh về phía pet: Rust đã dừng pet và gửi thời lượng một vòng GIF Ngạc nhiên (ms).
  startleRef.current = (ms) => {
    if (!modelRef.current?.puzzled || draggingRef.current) return;
    void playReaction("puzzled", ms);
  };

  const onPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    // Chưa vội coi là kéo: chỉ bắt đầu kéo khi di chuyển > 4px hoặc giữ > 180ms.
    window.clearTimeout(press.current?.timer);
    press.current = {
      x: e.screenX,
      y: e.screenY,
      started: false,
      timer: window.setTimeout(beginDrag, 180),
    };
  };

  const onPointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const p = press.current;
    if (p && !p.started && Math.hypot(e.screenX - p.x, e.screenY - p.y) > 4) beginDrag();
  };

  const finishPress = (e: React.PointerEvent<HTMLDivElement>, canPoke: boolean) => {
    const p = press.current;
    press.current = null;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
    if (!p) return;
    window.clearTimeout(p.timer);
    if (!p.started) {
      if (canPoke) poke();
      return;
    }
    if (!draggingRef.current) return;
    draggingRef.current = false;
    setDragging(false);
    setAnim("roll"); // đổi ngay khi buông, không chờ Rust phản hồi
    // đợi drag_start xong để 2 lệnh không bị đảo thứ tự
    startP.current = startP.current.then(() => invoke("drag_end")).catch(() => {});
  };

  const onPointerUp = (e: React.PointerEvent<HTMLDivElement>) => finishPress(e, true);
  const onPointerCancel = (e: React.PointerEvent<HTMLDivElement>) => finishPress(e, false);

  // Góc xoay mục tiêu: đang bay thì theo đường cong, đang đu thì theo tư thế đu, còn lại theo mặt bám.
  const targetRot =
    anim === "fly"
      ? flyAngle(model, fly)
      : anim === "swing"
        ? swingRotation(model)
        : anim === "puzzled" || anim === "angry"
          ? 0
          : SURFACE_ROTATION[surface ?? "floor"];
  const rot = nearestAngle(targetRot, rotRef.current);
  rotRef.current = rot;

  return (
    <div
      className={`pet${dragging ? " dragging" : ""}`}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerCancel}
    >
      <div
        className={`sprite${anim === "puzzled" || anim === "angry" ? " breaking" : ""}${easing ? " easing" : ""}`}
        style={{
          // có ảnh Dịch chuyển thì ảnh tự lo hiệu ứng (phát đủ một vòng); không có mới mờ/thu nhỏ ảnh đứng yên
          ...(teleSprite ? {} : tele?.phase === "out"
            ? { opacity: 0, transform: "scale(0.35)", filter: "brightness(2.6) saturate(0.4)", transition: `opacity ${tele.ms}ms ease-in, transform ${tele.ms}ms ease-in, filter ${tele.ms}ms ease-in` }
            : tele?.phase === "in"
              ? { opacity: 1, transform: "scale(1)", filter: "none", transition: `opacity ${tele.ms}ms ease-out, transform ${tele.ms}ms cubic-bezier(.2,1.6,.4,1), filter ${tele.ms}ms ease-out` }
              : {}),
          // `rotate` (xoay theo mặt bám) và `scale` (lật theo hướng nhìn, chỉ kiểu "mặt bên") là hai thuộc tính
          // riêng: lật trong hệ trục sprite rồi mới xoay, và chỉ `rotate` có transition nên lật là tức thì.
          // Cùng một góc nhìn cho mọi hành động; đang đu dây thì lật theo hướng đu, còn lại theo hướng đi.
          // Đang bay: ảnh xoay theo đúng vector của đường cong và nhìn về hướng bay (cố định cả chuyến).
          rotate: `${rot}deg`,
          scale: `${anim === "fly" ? facingFlip(model, fly.dir) : anim === "swing" ? facingFlip(model, swingFacing(model, swingDir)) : facingFlip(model, facing)} 1`,
        }}
      >
        {model && anim === "idle" && !teleBusy && !reaction && greeting && (
          // chào khi mở app / quay lại: một vòng GIF rồi về PNG
          <Pic src={greeting.url} percent={percentOf(model, greeting.scale)} alt="POBIY chào" tf={tfOf(model, greeting.key)} />
        )}
        {model && anim === "idle" && teleSprite && !teleArtDone && (
          // dịch chuyển: ảnh Dịch chuyển (sk_teleport) phát xuôi một lần ở chỗ biến mất, rồi PHÁT NGƯỢC một lần ở chỗ hiện ra
          tele?.phase === "in" && model.extra?.sk_teleport ? (
            <ReverseAnim
              key={teleSeq}
              src={assetUrl(model.extra.sk_teleport, model.rev)}
              percent={percentOf(model, model.extraScales?.sk_teleport ?? 1)}
              alt="POBIY dịch chuyển"
              tf={tfOf(model, "sk_teleport")}
            />
          ) : (
            <AnimPic
              key={teleSeq}
              model={model}
              path={model.extra?.sk_teleport ?? null}
              scale={model.extraScales?.sk_teleport ?? 1}
              alt="POBIY dịch chuyển"
              lookKey="sk_teleport"
            />
          )
        )}
        {model && anim === "idle" && !teleBusy && !reaction && !greeting && <IdleSprite model={model} />}
        {model && anim === "idle" && !teleBusy && reaction && (
          // phản ứng khi bị bấm / giật mình: đúng một vòng GIF; vẫn xoay theo mặt đang bám
          <Pic
            src={reaction.url}
            percent={percentOf(model, reaction.kind === "angry" ? model.scaleAngry : model.scalePuzzled)}
            alt="POBIY"
            tf={tfOf(model, reaction.kind)}
          />
        )}
        {model && anim === "walk" && (
          // chưa có GIF đi thì đứng yên bằng PNG
          <AnimPic model={model} path={model.walk} scale={model.scaleWalk} alt="POBIY" lookKey="walk" />
        )}
        {model && anim === "swing" && (
          // đu tơ: dùng ảnh khả năng đặc biệt của Đu dây (sk_swing) và giữ nguyên tư thế người vẽ;
          // chưa có thì để ảnh đứng yên (lật ngược) chứ không phát ảnh đi bộ khi đang treo trên dây
          model.extra?.sk_swing ? (
            <AnimPic
              model={model}
              path={model.extra.sk_swing}
              scale={model.extraScales?.sk_swing ?? 1}
              alt="POBIY đu tơ"
              lookKey="sk_swing"
            />
          ) : (
            <IdleSprite model={model} />
          )
        )}
        {model && anim === "fly" && (
          // bay: ảnh khả năng đặc biệt Bay (sk_fly) tự xoay theo đường bay; chưa có thì dùng ảnh đứng yên
          model.extra?.sk_fly ? (
            <AnimPic
              model={model}
              path={model.extra.sk_fly}
              scale={model.extraScales?.sk_fly ?? 1}
              alt="POBIY bay"
              lookKey="sk_fly"
            />
          ) : (
            <IdleSprite model={model} />
          )
        )}
        {model && anim === "roll" && (
          <AnimPic model={model} path={model.roll} scale={model.scaleRoll} alt="POBIY" lookKey="roll" />
        )}
        {model && anim === "puzzled" && (
          <AnimPic model={model} path={model.puzzled} scale={model.scalePuzzled} alt="POBIY ngạc nhiên" lookKey="puzzled" />
        )}
        {model && anim === "scare" && (
          <AnimPic model={model} path={model.scare} scale={model.scaleScare} alt="POBIY sợ hãi" lookKey="scare" />
        )}
        {model && anim === "dizzy" && (
          // cầm rồi quay vòng tròn; thiếu dizzy.gif thì AnimPic rơi về PNG đứng yên
          <AnimPic
            model={model}
            path={model.extra?.dizzy ?? null}
            scale={model.extraScales?.dizzy ?? 1}
            alt="POBIY chóng mặt"
            lookKey="dizzy"
          />
        )}
        {model && anim === "drowsy" && <DrowsySprite model={model} onAsleep={setDrowsyAsleep} />}
        {model && anim === "sleep" && (
          <FrozenAnim model={model} path={model.sleep} scale={model.scaleSleep} alt="POBIY ngủ" lookKey="sleep" />
        )}
        {model && anim === "angry" && (
          <AnimPic model={model} path={model.angry} scale={model.scaleAngry} alt="POBIY tức giận" lookKey="angry" />
        )}
      </div>
      {/* Hiệu ứng ngủ bám theo ảnh ngủ: xoay/lật cùng mặt bám như nhân vật (chữ vẫn thẳng đứng), nên luôn nằm
          đúng chỗ trên đầu dù đang ở sàn, tường hay trần; vị trí người dùng chỉnh cũng đi theo nhân vật. */}
      {model && (anim === "sleep" || (anim === "drowsy" && drowsyAsleep)) && model.sleepFx !== false && (
        <SleepFxLayer
          percent={percentOf(model, model.scaleSleep)}
          rotation={SURFACE_ROTATION[surface ?? "floor"]}
          flip={facingFlip(model, facing)}
          {...fxStyleOf(model)}
        />
      )}
    </div>
  );
}