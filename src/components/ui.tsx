import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";

/* ---------- Icon (SVG nội tuyến, không phụ thuộc thư viện) ---------- */

const ICONS: Record<string, string> = {
  /* điều hướng */
  character: "M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8ZM4 21a8 8 0 0 1 16 0",
  paw: "M5.5 9.4a1.6 1.6 0 1 0 0 3.2 1.6 1.6 0 0 0 0-3.2ZM9 5a1.6 1.6 0 1 0 0 3.2A1.6 1.6 0 0 0 9 5ZM15 5a1.6 1.6 0 1 0 0 3.2A1.6 1.6 0 0 0 15 5ZM18.5 9.4a1.6 1.6 0 1 0 0 3.2 1.6 1.6 0 0 0 0-3.2ZM12 11c-3 0-5.5 3-5.5 5.5 0 1.9 1.5 2.5 3 2.2.9-.2 1.6-.4 2.5-.4s1.6.2 2.5.4c1.5.3 3-.3 3-2.2C17.5 14 15 11 12 11Z",
  skill: "M13 2 4 14h7l-1 8 9-12h-7l1-8Z",
  system: "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6Zm7.4-3a7.4 7.4 0 0 0-.1-1.2l2-1.5-2-3.4-2.3.9a7.5 7.5 0 0 0-2-1.2L14.6 3h-4l-.4 2.6a7.5 7.5 0 0 0-2 1.2l-2.3-.9-2 3.4 2 1.5a7.4 7.4 0 0 0 0 2.4l-2 1.5 2 3.4 2.3-.9a7.5 7.5 0 0 0 2 1.2l.4 2.6h4l.4-2.6a7.5 7.5 0 0 0 2-1.2l2.3.9 2-3.4-2-1.5c.1-.4.1-.8.1-1.2Z",
  /* chức năng */
  walk: "M4 12h16M8 8l-4 4 4 4M16 8l4 4-4 4",
  zone: "M4 6h16v12H4ZM8 10h8v4H8Z",
  moon: "M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5Z",
  cursor: "m4 4 7 17 2.5-7.5L21 11 4 4Z",
  chat: "M4 5h16v11H9l-5 4V5Z",
  minimize: "M4 5h16v14H4ZM8 15h6",
  alert: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18ZM12 8v5M12 16.5h.01",
  teleport: "M12 3c3.3 0 6 4 6 9s-2.7 9-6 9-6-4-6-9 2.7-9 6-9ZM12 8c1.4 0 2.4 1.8 2.4 4s-1 4-2.4 4-2.4-1.8-2.4-4 1-4 2.4-4Z",
  swap: "M7 4 3 8l4 4M3 8h14M17 20l4-4-4-4M21 16H7",
  fly: "M21 3 3 10.5l7 2.5 2.5 7L21 3ZM10 13 21 3",
  route: "M3 18c3-10 15-10 18 0M3 18h.01M21 18h.01",
  target: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18ZM12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8ZM12 12h.01",
  sparkle: "M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8L12 3ZM19 15l.7 2 2 .7-2 .7-.7 2-.7-2-2-.7 2-.7.7-2Z",
  throw: "M5 19 19 5M9 5h10v10",
  web: "M12 3v18M3 12h18M5.6 5.6l12.8 12.8M18.4 5.6 5.6 18.4M12 7l4.2 1.8L17 12l-1.8 4.2L12 17l-4.2-1.8L7 12l1.8-4.2L12 7Z",
  circle: "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16Z",
  timer: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18ZM12 7v5l3 2",
  power: "M12 3v9M6.3 6.3a8 8 0 1 0 11.4 0",
  refresh: "M21 12a9 9 0 1 1-3-6.7L21 8M21 3v5h-5",
  reset: "M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5",
  gauge: "M4 18a8 8 0 1 1 16 0M12 18l4-6",
  size: "M4 14v6h6M20 10V4h-6M4 20l7-7M20 4l-7 7",
  image: "M3 5h18v14H3ZM3 16l5-5 4 4 3-3 6 6M9 9.5h.01",
  eye: "M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12ZM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6Z",
  dice: "M4 4h16v16H4ZM8.5 8.5h.01M15.5 8.5h.01M12 12h.01M8.5 15.5h.01M15.5 15.5h.01",
  back: "M15 6l-6 6 6 6",
  plus: "M12 5v14M5 12h14",
  check: "M5 12.5l4.5 4.5L19 7.5",
};

export function Icon({ name, size = 18 }: { name: keyof typeof ICONS | string; size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={ICONS[name] ?? ""} />
    </svg>
  );
}

/* ---------- Bố cục ---------- */

export function PageHeader({ title, desc, icon }: { title: string; desc?: string; icon?: string }) {
  return (
    <header className="page-head">
      {icon && (
        <span className="page-head-ico">
          <Icon name={icon} size={20} />
        </span>
      )}
      <div>
        <h1>{title}</h1>
        {desc && <p>{desc}</p>}
      </div>
    </header>
  );
}

export function Card({
  title,
  icon,
  desc,
  children,
  collapsible,
  defaultOpen = false,
  wide,
}: {
  title?: string;
  /** tên icon (xem `ICONS`) đặt trước tiêu đề. */
  icon?: string;
  desc?: string;
  children: ReactNode;
  /** true = thẻ thu gọn dạng dropdown: bấm tiêu đề để xổ ra / gập lại (cần có `title`). */
  collapsible?: boolean;
  defaultOpen?: boolean;
  /** true = thẻ chiếm cả hàng của lưới (chỉ ảnh hưởng bố cục). */
  wide?: boolean;
}) {
  const [open, setOpen] = useState(defaultOpen);
  if (collapsible && title) {
    return (
      <section className={`card card-collapsible${open ? " open" : ""}${wide ? " wide" : ""}`}>
        <button
          type="button"
          className="card-toggle"
          aria-expanded={open}
          onClick={() => setOpen((o) => !o)}
        >
          <span className="card-toggle-text">
            <h3>{icon && <span className="card-ico"><Icon name={icon} size={16} /></span>}{title}{desc && <span className="row-q" title={desc} aria-label={desc} role="img" tabIndex={0}>?</span>}</h3>
          </span>
          <svg className="card-chevron" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <path d="M6 9l6 6 6-6" />
          </svg>
        </button>
        {open && (
          <>
            <div className="card-body">{children}</div>
          </>
        )}
      </section>
    );
  }
  return (
    <section className={`card${wide ? " wide" : ""}`}>
      {(title || desc) && (
        <div className="card-head">
          {title ? (
            <h3>{icon && <span className="card-ico"><Icon name={icon} size={16} /></span>}{title}{desc && <span className="row-q" title={desc} aria-label={desc} role="img" tabIndex={0}>?</span>}</h3>
          ) : (
            <p>{desc}</p>
          )}
        </div>
      )}
      <div className="card-body">{children}</div>
    </section>
  );
}

export function Row({
  label,
  hint,
  disabled,
  children,
}: {
  label: string;
  hint?: string;
  disabled?: boolean;
  children: ReactNode;
}) {
  return (
    <div className={`row${disabled ? " is-disabled" : ""}`}>
      <div className="row-text">
        <span className="row-label">{label}</span>
        {hint && (
          <span className="row-q" title={hint} aria-label={hint} role="img" tabIndex={0}>
            ?
          </span>
        )}
      </div>
      <div className="row-control">{children}</div>
    </div>
  );
}

/** Lưới thẻ nhỏ gọn (2 cột khi đủ rộng, tự về 1 cột khi hẹp). */
export function CardGrid({ children }: { children: ReactNode }) {
  return <div className="cgrid">{children}</div>;
}

/** Khối "Nâng cao" có thể mở rộng; chứa các tùy chọn ít dùng nhưng vẫn truy cập được. */
export function Advanced({ children, label = "Nâng cao" }: { children: ReactNode; label?: string }) {
  const [open, setOpen] = useState(false);
  return (
    <section className={`adv${open ? " open" : ""}`}>
      <button type="button" className="adv-toggle" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M9 6l6 6-6 6" />
        </svg>
        <b>{label}</b>
        <span>{open ? "Thu gọn" : "Thông số chi tiết"}</span>
      </button>
      {open && <div className="cgrid adv-body">{children}</div>}
    </section>
  );
}

export function Note({ children }: { children: ReactNode }) {
  return <p className="note">{children}</p>;
}

/* ---------- Điều khiển ---------- */

export function Toggle({
  checked,
  onChange,
  disabled,
  label,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  disabled?: boolean;
  label: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      className={`toggle${checked ? " on" : ""}`}
      onClick={() => onChange(!checked)}
    >
      <span className="knob" />
    </button>
  );
}

interface SliderProps {
  value: number;
  min: number;
  max: number;
  step?: number;
  unit?: string;
  disabled?: boolean;
  label: string;
  /** `commit = false` khi đang kéo (xem trước), `true` khi thả (lưu). */
  onChange: (v: number, commit: boolean) => void;
}

export function Slider({ value, min, max, step = 1, unit = "", disabled, label, onChange }: SliderProps) {
  const pct = ((Math.min(Math.max(value, min), max) - min) / (max - min)) * 100;
  return (
    <div className="slider">
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        disabled={disabled}
        aria-label={label}
        style={{ "--p": `${pct}%` } as CSSProperties}
        onChange={(e) => onChange(+e.target.value, false)}
        onPointerUp={(e) => onChange(+e.currentTarget.value, true)}
        onKeyUp={(e) => onChange(+e.currentTarget.value, true)}
      />
      <output className="slider-value">
        {value}
        {unit}
      </output>
    </div>
  );
}

/**
 * Ô số có bản nháp: gõ thoải mái (kể cả xóa trống), chỉ kẹp và lưu khi rời ô hoặc nhấn Enter.
 * Tránh lỗi cũ: mỗi phím gõ đã bị kẹp/ghi ngay nên không gõ được "10" hay "0,5".
 */
export function NumberField({
  value,
  min,
  max,
  step = 1,
  decimals = 0,
  suffix,
  disabled,
  label,
  onCommit,
}: {
  value: number;
  min: number;
  max: number;
  step?: number;
  decimals?: number;
  suffix?: string;
  disabled?: boolean;
  label: string;
  onCommit: (v: number) => void;
}) {
  const [draft, setDraft] = useState(String(value));
  useEffect(() => setDraft(String(value)), [value]);

  const commit = () => {
    const parsed = Number(draft.replace(",", "."));
    if (draft.trim() === "" || !Number.isFinite(parsed)) {
      setDraft(String(value));
      return;
    }
    const f = 10 ** decimals;
    const next = Math.min(Math.max(Math.round(parsed * f) / f, min), max);
    setDraft(String(next));
    if (next !== value) onCommit(next);
  };

  return (
    <span className="numfield">
      <input
        type="number"
        inputMode="decimal"
        min={min}
        max={max}
        step={step}
        value={draft}
        disabled={disabled}
        aria-label={label}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key === "Enter") e.currentTarget.blur();
          if (e.key === "Escape") setDraft(String(value));
        }}
      />
      {suffix && <span className="numfield-suffix">{suffix}</span>}
    </span>
  );
}

/** Ô văn bản có bản nháp: chỉ lưu khi rời ô / Enter (không ghi đĩa mỗi phím). */
export function TextField({
  value,
  maxLength,
  label,
  onCommit,
}: {
  value: string;
  maxLength?: number;
  label: string;
  onCommit: (v: string) => void;
}) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  const commit = () => {
    if (draft !== value) onCommit(draft);
  };
  return (
    <input
      className="textfield"
      type="text"
      value={draft}
      maxLength={maxLength}
      aria-label={label}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") e.currentTarget.blur();
        if (e.key === "Escape") setDraft(value);
      }}
    />
  );
}

export interface ChoiceOption<T extends string> {
  value: T;
  title: string;
  desc: string;
}

/** Nhóm thẻ chọn một (chế độ di chuyển, mức hoạt động...). */
export function ChoiceCards<T extends string>({
  options,
  value,
  onChange,
  label,
}: {
  options: ChoiceOption<T>[];
  value: T;
  onChange: (v: T) => void;
  label: string;
}) {
  return (
    <div className="choices" role="radiogroup" aria-label={label}>
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={o.value === value}
          className={`choice${o.value === value ? " on" : ""}`}
          onClick={() => onChange(o.value)}
        >
          <span className="choice-tick">{o.value === value && <Icon name="check" size={12} />}</span>
          <b>{o.title}</b>
          <span>{o.desc}</span>
        </button>
      ))}
    </div>
  );
}

/** Nhóm nút bấm chọn một (gọn hơn ChoiceCards, dùng thay cho ô chọn xổ xuống). */
export function Segmented<T extends string | number>({
  options,
  value,
  onChange,
  label,
}: {
  options: { value: T; label: string }[];
  value: T;
  onChange: (v: T) => void;
  label: string;
}) {
  return (
    <div className="seg" role="radiogroup" aria-label={label}>
      {options.map((o) => (
        <button
          key={String(o.value)}
          type="button"
          role="radio"
          aria-checked={o.value === value}
          className={`seg-btn${o.value === value ? " on" : ""}`}
          onClick={() => onChange(o.value)}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

/** Chọn màu: các màu gợi ý + bảng màu của hệ thống. `commit = false` khi đang kéo, `true` khi chốt. */
export function ColorField({
  value,
  swatches,
  label,
  onChange,
}: {
  value: string;
  swatches: string[];
  label: string;
  onChange: (hex: string, commit: boolean) => void;
}) {
  const input = useRef<HTMLInputElement>(null);
  const latest = useRef(onChange);
  latest.current = onChange;

  // Sự kiện `change` gốc chỉ bắn khi người dùng đóng bảng màu → lúc đó mới lưu.
  useEffect(() => {
    const el = input.current;
    if (!el) return;
    const done = () => latest.current(el.value, true);
    el.addEventListener("change", done);
    return () => el.removeEventListener("change", done);
  }, []);

  return (
    <div className="colorfield">
      <div className="swatches">
        {swatches.map((c) => (
          <button
            key={c}
            type="button"
            className={`swatch${c.toLowerCase() === value.toLowerCase() ? " on" : ""}`}
            style={{ background: c }}
            aria-label={`Màu ${c}`}
            onClick={() => onChange(c, true)}
          />
        ))}
      </div>
      <input
        ref={input}
        className="colorpick"
        type="color"
        value={value}
        aria-label={label}
        onChange={(e) => onChange(e.target.value, false)}
      />
      <code className="hex">{value}</code>
    </div>
  );
}