import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";

/* ---------- Icon (SVG nội tuyến, không phụ thuộc thư viện) ---------- */

const ICONS: Record<string, string> = {
  character: "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8Zm-7 8a7 7 0 0 1 14 0",
  move: "M5 12h14m0 0-5-5m5 5-5 5M5 5v14",
  screen: "M3 5h18v11H3zM8 20h8m-4-4v4",
  web: "M12 3v6m0 0a3 3 0 1 0 0 6 3 3 0 0 0 0-6Zm0 6v6M5 21l7-6 7 6M5 4l7 5 7-5",
  sleep: "M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5Z",
  perf: "M4 18a8 8 0 1 1 16 0M12 18l4-6",
  system: "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6Zm7.4-3a7.4 7.4 0 0 0-.1-1.2l2-1.5-2-3.4-2.3.9a7.5 7.5 0 0 0-2-1.2L14.6 3h-4l-.4 2.6a7.5 7.5 0 0 0-2 1.2l-2.3-.9-2 3.4 2 1.5a7.4 7.4 0 0 0 0 2.4l-2 1.5 2 3.4 2.3-.9a7.5 7.5 0 0 0 2 1.2l.4 2.6h4l.4-2.6a7.5 7.5 0 0 0 2-1.2l2.3.9 2-3.4-2-1.5c.1-.4.1-.8.1-1.2Z",
  skill: "M12 3l2.4 5.6L20 11l-5.6 2.4L12 19l-2.4-5.6L4 11l5.6-2.4ZM19 3v4M17 5h4",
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
  desc,
  children,
  collapsible,
  defaultOpen = false,
  wide,
}: {
  title?: string;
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
            <h3>{title}</h3>
          </span>
          <svg className="card-chevron" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <path d="M6 9l6 6 6-6" />
          </svg>
        </button>
        {open && (
          <>
            {desc && (
              <div className="card-head card-head-open">
                <p>{desc}</p>
              </div>
            )}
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
          {title && <h3>{title}</h3>}
          {desc && <p>{desc}</p>}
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