import { SleepFxLayer, fxStyleOf, SLEEP_FX_OFFSET_MAX } from "../../../components/SleepFx";
import type { SkillChoice } from "../../../lib/settingsTypes";
import { useCallback, useEffect, useRef, useState, type PointerEvent as ReactPointerEvent, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
    assetUrl,
    displayModelName,
    EXTRA_LABELS,
    SKILL_EXTRA,
    lookOf,
    lookTransform,
    percentOf,
    SURFACE_ROTATION,
    toParams,
    type ExtraKey,
    type Look,
    type ModelView,
    type ModelsView,
    type SlotKind,
    type SurfaceName,
    type WalkStyle,
} from "../../../lib/models";
import { Card, ChoiceCards, ColorField, Icon, NumberField, PageHeader, Row, Slider, TextField, Toggle } from "../../../components/ui";

const SCALE_MIN_PCT = 50;
const SCALE_MAX_PCT = 300;
const WAIT_MIN_S = 0.5;
const WAIT_MAX_S = 600;
const FX_SWATCHES = ["#ffffff", "#fff7ed", "#ff5078", "#ff9f43", "#63d5b8", "#53bfe8", "#9a7bff", "#3b3f8f", "#12142b"];



interface SlotCardProps {
    label: string;
    hint?: string;
    /** nhãn nhỏ cạnh tên ô, ví dụ "Bắt buộc" */
    badge?: string;
    kind: "png" | "gif";
    src: string | null;
    scale: number;
    /** xoay / lật riêng của ảnh này */
    look: Look;
    onFile: (file: File) => void;
    onRemove?: () => void;
    onScale: (scale: number, commit: boolean) => void;
    onLook: (look: Look, commit: boolean) => void;
}

/** Một ô ảnh: kéo-thả hoặc bấm chọn file, xem trước chạy ngay, scale riêng, nút xóa ảnh. */
function SlotCard({ label, hint, badge, kind, src, scale, look, onFile, onRemove, onScale, onLook }: SlotCardProps) {
    const [over, setOver] = useState(false);
    const [more, setMore] = useState(false);
    const input = useRef<HTMLInputElement>(null);
    const pct = Math.round(scale * 100);

    const take = (files: FileList | null) => {
        const f = files?.[0];
        if (f) onFile(f);
    };

    return (
        <div className={`mslot${src ? "" : " empty"}${more ? " more" : ""}`}>
            <div
                className={`mdrop${over ? " over" : ""}`}
                role="button"
                tabIndex={0}
                title={kind === "png" ? "Kéo ảnh vào đây hoặc bấm để chọn ảnh PNG" : "Kéo ảnh vào đây hoặc bấm để chọn ảnh GIF hoặc PNG"}
                onClick={() => input.current?.click()}
                onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        input.current?.click();
                    }
                }}
                onDragOver={(e) => {
                    e.preventDefault();
                    setOver(true);
                }}
                onDragLeave={() => setOver(false)}
                onDrop={(e) => {
                    e.preventDefault();
                    setOver(false);
                    take(e.dataTransfer.files);
                }}
            >
                {src ? (
                    <img src={src} alt={label} draggable={false} style={{ transform: lookTransform(look) }} />
                ) : (
                    <span>
                        <Icon name="plus" size={20} />
                        {kind === "png" ? "PNG" : "GIF/PNG"}
                    </span>
                )}
            </div>
            <div className="minfo">
                <div className="minfo-top">
                    <b>
                        {label}
                        {badge && <span className="mtag">{badge}</span>}
                        {hint && (
                            <span className="row-q" title={hint} aria-label={hint} role="img" tabIndex={0}>
                                ?
                            </span>
                        )}
                    </b>
                </div>
                <div className="mbtns">
                    <button type="button" className="link" aria-expanded={more} onClick={() => setMore((o) => !o)}>
                        {more ? "Thu gọn" : "Cỡ · xoay · lật"}
                    </button>
                    {src && onRemove && (
                        <button className="link danger" onClick={onRemove}>
                            Xóa ảnh
                        </button>
                    )}
                </div>
                {more && (
                    <>
                        <div className="mrow">
                            <span className="mrow-label">Cỡ</span>
                            <Slider
                                label={`Cỡ ảnh ${label}`}
                                min={SCALE_MIN_PCT}
                                max={SCALE_MAX_PCT}
                                step={1}
                                unit="%"
                                value={pct}
                                disabled={!src}
                                onChange={(v, commit) => onScale(v / 100, commit)}
                            />
                        </div>
                        <div className="mrow">
                            <span className="mrow-label">Xoay</span>
                            <Slider
                                label={`Xoay ảnh ${label}`}
                                min={-180}
                                max={180}
                                step={5}
                                unit="°"
                                value={look.rotation}
                                disabled={!src}
                                onChange={(v, commit) => onLook({ ...look, rotation: v }, commit)}
                            />
                        </div>
                        <div className="mrow">
                            <span className="mrow-label">Lật</span>
                            <button
                                type="button"
                                className={`btn mflip${look.flip ? " on" : ""}`}
                                aria-pressed={look.flip}
                                disabled={!src}
                                title="Lật ngang ảnh (soi gương trái – phải)"
                                onClick={() => onLook({ ...look, flip: !look.flip }, true)}
                            >
                                {look.flip ? "Đã lật ngang" : "Lật ngang"}
                            </button>
                        </div>
                    </>
                )}
            </div>
            <input
                ref={input}
                type="file"
                hidden
                accept={kind === "png" ? ".png,image/png" : ".gif,.png,image/gif,image/png"}
                onChange={(e) => {
                    take(e.target.files);
                    e.target.value = ""; // cho phép chọn lại đúng file đó
                }}
            />
        </div>
    );
}

const SURFACE_OPTIONS: { key: SurfaceName; label: string }[] = [
    { key: "floor", label: "Sàn" },
    { key: "left", label: "Trái" },
    { key: "ceiling", label: "Trần" },
    { key: "right", label: "Phải" },
];

const FX_DEFAULT_PATCH: Partial<ModelView> = {
    sleepFxSize: 1,
    sleepFxText: "Z z z",
    sleepFxColor: "#ffffff",
    sleepFxOutlineColor: "#3b3f8f",
    sleepFxOutline: 1,
    sleepFxX: 0,
    sleepFxY: 0,
};

const clampOffset = (v: number) => Math.max(-SLEEP_FX_OFFSET_MAX, Math.min(SLEEP_FX_OFFSET_MAX, Math.round(v * 2) / 2));

interface FxCardProps {
    model: ModelView;
    /** ảnh Ngủ (hoặc ảnh đứng yên nếu chưa có) để xem trước */
    src: string | null;
    look: Look;
    onChange: (change: Partial<ModelView>, commit: boolean) => void;
}

/**
 * Thẻ "Hiệu ứng ngủ" — cùng khung `.mslot` với các ô ảnh khác (gọn khi thu, bấm “Tùy chỉnh” để mở rộng).
 * Bản xem trước dựng y hệt cửa sổ nhân vật (cùng `percentOf`, cùng lớp xoay theo mặt bám) nên chữ hiện ở đâu
 * ở đây thì ngoài màn hình cũng ở đúng chỗ đó; có thể chọn xem trên sàn/tường/trần và kéo chữ để đặt vị trí.
 */
function FxCard({ model, src, look, onChange }: FxCardProps) {
    const [more, setMore] = useState(false);
    const [surface, setSurface] = useState<SurfaceName>("floor");
    const stageRef = useRef<HTMLDivElement>(null);
    const on = model.sleepFx !== false;
    const percent = percentOf(model, model.scaleSleep);
    const rotation = SURFACE_ROTATION[surface];
    const x = model.sleepFxX ?? 0;
    const y = model.sleepFxY ?? 0;

    /** Kéo chữ trong ô xem trước: đổi độ lệch màn hình sang hệ trục nhân vật (ngược phép xoay của mặt đang xem). */
    const grab = (e: ReactPointerEvent<HTMLDivElement>) => {
        const stage = stageRef.current;
        if (!stage || !on) return;
        e.preventDefault();
        const boxPx = (stage.getBoundingClientRect().width * percent) / 100;
        if (boxPx <= 0) return;
        const sx = e.clientX;
        const sy = e.clientY;
        const rad = (rotation * Math.PI) / 180;
        const cos = Math.cos(rad);
        const sin = Math.sin(rad);
        const at = (ev: PointerEvent): Partial<ModelView> => {
            const dx = ev.clientX - sx;
            const dy = ev.clientY - sy;
            const lx = dx * cos + dy * sin;
            const ly = -dx * sin + dy * cos;
            return { sleepFxX: clampOffset(x + (lx / boxPx) * 100), sleepFxY: clampOffset(y - (ly / boxPx) * 100) };
        };
        const move = (ev: PointerEvent) => onChange(at(ev), false);
        const stop = () => {
            window.removeEventListener("pointermove", move);
            window.removeEventListener("pointerup", up);
            window.removeEventListener("pointercancel", up);
        };
        const up = (ev: PointerEvent) => {
            stop();
            onChange(at(ev), true);
        };
        window.addEventListener("pointermove", move);
        window.addEventListener("pointerup", up);
        window.addEventListener("pointercancel", up);
    };

    return (
        <div className={`mslot fxslot${more ? " more" : ""}${on ? "" : " off"}`}>
            <div className="fxleft">
                <div className="fx-stage" ref={stageRef} title={more ? "Kéo chữ để đặt vị trí" : undefined}>
                    {src && (
                        <div className="fxp-sprite" style={{ rotate: `${rotation}deg` }}>
                            <img
                                src={src}
                                alt=""
                                draggable={false}
                                style={{ width: `${percent}%`, height: `${percent}%`, transform: lookTransform(look) }}
                            />
                        </div>
                    )}
                    {on && (
                        <SleepFxLayer
                            percent={percent}
                            rotation={rotation}
                            onGrab={more ? grab : undefined}
                            {...fxStyleOf(model)}
                        />
                    )}
                </div>
                {more && (
                    <div className="fxsurfaces" role="group" aria-label="Xem trước khi nhân vật bám vào">
                        {SURFACE_OPTIONS.map((o) => (
                            <button
                                key={o.key}
                                type="button"
                                className={`btn mflip${surface === o.key ? " on" : ""}`}
                                aria-pressed={surface === o.key}
                                onClick={() => setSurface(o.key)}
                            >
                                {o.label}
                            </button>
                        ))}
                    </div>
                )}
            </div>
            <div className="minfo">
                <div className="minfo-top">
                    <b>
                        Hiệu ứng ngủ
                        <span
                            className="row-q"
                            title="Chữ bay lên trên đầu nhân vật khi đang ngủ, đi theo nhân vật lên tường và trần. Không cần thêm ảnh."
                            aria-label="Chữ bay lên trên đầu nhân vật khi đang ngủ, đi theo nhân vật lên tường và trần. Không cần thêm ảnh."
                            role="img"
                            tabIndex={0}
                        >
                            ?
                        </span>
                    </b>
                    <Toggle label="Hiện hiệu ứng ngủ" checked={on} onChange={(sleepFx) => onChange({ sleepFx }, true)} />
                </div>
                <div className="mbtns">
                    <button type="button" className="link" aria-expanded={more} onClick={() => setMore((o) => !o)}>
                        {more ? "Thu gọn" : "Chữ · cỡ · màu · vị trí"}
                    </button>
                </div>
                {more && (
                    <div className="fxfields" aria-disabled={!on}>
                        <div className="mrow">
                            <span className="mrow-label fx">Chữ</span>
                            <TextField
                                label="Chữ của hiệu ứng ngủ"
                                value={model.sleepFxText ?? "Z z z"}
                                maxLength={20}
                                onCommit={(sleepFxText) => onChange({ sleepFxText }, true)}
                            />
                        </div>
                        <p className="fxhelp">Cách nhau bằng dấu cách để bay lần lượt</p>
                        <div className="mrow">
                            <span className="mrow-label fx">Cỡ</span>
                            <Slider
                                label="Cỡ hiệu ứng ngủ"
                                min={50}
                                max={200}
                                step={5}
                                unit="%"
                                value={Math.round((model.sleepFxSize ?? 1) * 100)}
                                onChange={(v, commit) => onChange({ sleepFxSize: v / 100 }, commit)}
                            />
                        </div>
                        <div className="mrow">
                            <span className="mrow-label fx">Ngang</span>
                            <Slider
                                label="Vị trí ngang của hiệu ứng ngủ"
                                min={-SLEEP_FX_OFFSET_MAX}
                                max={SLEEP_FX_OFFSET_MAX}
                                step={1}
                                unit="%"
                                value={Math.round(x)}
                                onChange={(v, commit) => onChange({ sleepFxX: v }, commit)}
                            />
                        </div>
                        <div className="mrow">
                            <span className="mrow-label fx">Dọc</span>
                            <Slider
                                label="Vị trí dọc của hiệu ứng ngủ"
                                min={-SLEEP_FX_OFFSET_MAX}
                                max={SLEEP_FX_OFFSET_MAX}
                                step={1}
                                unit="%"
                                value={Math.round(y)}
                                onChange={(v, commit) => onChange({ sleepFxY: v }, commit)}
                            />
                        </div>
                        <p className="fxhelp">Hoặc kéo chữ trong ô xem trước. Vị trí xoay theo nhân vật khi bám tường, trần.</p>
                        <div className="mrow">
                            <span className="mrow-label fx">Màu chữ</span>
                            <ColorField
                                label="Màu chữ hiệu ứng ngủ"
                                value={model.sleepFxColor ?? "#ffffff"}
                                swatches={FX_SWATCHES}
                                onChange={(sleepFxColor, commit) => onChange({ sleepFxColor }, commit)}
                            />
                        </div>
                        <div className="mrow">
                            <span className="mrow-label fx">Màu viền</span>
                            <ColorField
                                label="Màu viền hiệu ứng ngủ"
                                value={model.sleepFxOutlineColor ?? "#3b3f8f"}
                                swatches={FX_SWATCHES}
                                onChange={(sleepFxOutlineColor, commit) => onChange({ sleepFxOutlineColor }, commit)}
                            />
                        </div>
                        <div className="mrow">
                            <span className="mrow-label fx">Dày viền</span>
                            <Slider
                                label="Độ dày viền hiệu ứng ngủ"
                                min={0}
                                max={4}
                                step={0.5}
                                unit="px"
                                value={model.sleepFxOutline ?? 1}
                                onChange={(v, commit) => onChange({ sleepFxOutline: v }, commit)}
                            />
                        </div>
                        <div className="mrow">
                            <span className="mrow-label fx" />
                            <button type="button" className="btn mflip" onClick={() => onChange(FX_DEFAULT_PATCH, true)}>
                                Đặt về mặc định
                            </button>
                        </div>
                    </div>
                )}
            </div>
        </div>
    );
}

/** Vùng thả/bấm để thêm một động tác đứng yên mới (idle_N+1.gif). */
function AddIdle({ onFile }: { onFile: (file: File) => void }) {
    const [over, setOver] = useState(false);
    const input = useRef<HTMLInputElement>(null);
    const take = (files: FileList | null) => {
        const f = files?.[0];
        if (f) onFile(f);
    };
    return (
        <>
            <button
                className={`btn wide madd${over ? " over" : ""}`}
                onClick={() => input.current?.click()}
                onDragOver={(e) => {
                    e.preventDefault();
                    setOver(true);
                }}
                onDragLeave={() => setOver(false)}
                onDrop={(e) => {
                    e.preventDefault();
                    setOver(false);
                    take(e.dataTransfer.files);
                }}
            >
                <Icon name="plus" size={16} /> Thêm ảnh động (GIF) hoặc ảnh tĩnh (PNG) khi đứng yên
            </button>
            <input
                ref={input}
                type="file"
                hidden
                accept=".gif,.png,image/gif,image/png"
                onChange={(e) => {
                    take(e.target.files);
                    e.target.value = "";
                }}
            />
        </>
    );
}

/** Một nhóm trên trang: tiêu đề (mô tả nằm trong dấu ? cạnh tiêu đề) rồi tới nội dung. */
function Section({ title, desc, children }: { title: string; desc?: string; children: ReactNode }) {
    return (
        <section className="msection">
            <h2 className="group-title">
                {title}
                {desc && (
                    <span className="row-q" title={desc} aria-label={desc} role="img" tabIndex={0}>
                        ?
                    </span>
                )}
            </h2>
            {children}
        </section>
    );
}

interface ModelSettingsProps {
    /** Kỹ năng đặc biệt đang chọn: quyết định tên của ô ảnh "Khả năng đặc biệt" (none thì ẩn). */
    skill: SkillChoice;
    petSize: number;
    petBox: string;
    onPetSize: (size: number, commit: boolean) => void;
}

export default function ModelSettings({ skill, petSize, petBox, onPetSize }: ModelSettingsProps) {
    const [data, setData] = useState<ModelsView | null>(null);
    const [sel, setSel] = useState<number | null>(null);
    const [error, setError] = useState("");
    const [confirmDelete, setConfirmDelete] = useState(false);

    const apply = useCallback((view: ModelsView) => {
        setData(view);
        setSel((prev) =>
            prev !== null && view.models.some((m) => m.id === prev)
                ? prev
                : (view.current ?? view.models[0]?.id ?? null),
        );
    }, []);

    useEffect(() => {
        invoke<ModelsView>("list_models")
            .then(apply)
            .catch((e) => setError(String(e)));
    }, [apply]);

    // Tray "Hiện POBIY" random lại model → cập nhật dấu "đang dùng" ở đây
    useEffect(() => {
        let dead = false;
        let un: (() => void) | undefined;
        listen<number | null>("models-changed", (e) =>
            setData((d) =>
                d
                    ? {
                          ...d,
                          current: e.payload,
                          models: d.models.map((m) => ({ ...m, isCurrent: m.id === e.payload })),
                      }
                    : d,
            ),
        )
            .then((u) => {
                if (dead) u();
                else un = u;
            })
            .catch(() => {});
        return () => {
            dead = true;
            un?.();
        };
    }, []);

    useEffect(() => setConfirmDelete(false), [sel]);

    if (!data) {
        return (
            <>
                <PageHeader icon="character" title="Nhân vật" />
                <p className={error ? "merror" : "note"}>{error || "Đang tải…"}</p>
            </>
        );
    }

    const model = data.models.find((m) => m.id === sel) ?? null;

    const run = async (job: () => Promise<ModelsView>) => {
        setError("");
        try {
            apply(await job());
        } catch (e) {
            setError(String(e));
        }
    };

    const upload = async (m: ModelView, slot: SlotKind, file: File, index?: number) => {
        if (file.size > data.maxFileMb * 1024 * 1024) {
            setError(
                `Ảnh quá lớn (${(file.size / 1048576).toFixed(1)} MB). Mỗi ảnh tối đa ${data.maxFileMb} MB.`,
            );
            return;
        }
        await run(async () => {
            const bytes = new Uint8Array(await file.arrayBuffer());
            const headers: Record<string, string> = { "x-model-id": String(m.id), "x-slot": slot };
            if (index !== undefined) headers["x-index"] = String(index);
            // dữ liệu file đi thẳng dạng nhị phân; Rust kiểm tra magic bytes PNG/GIF
            return invoke<ModelsView>("import_model_file", bytes, { headers });
        });
    };

    const removeFile = (m: ModelView, slot: SlotKind, index?: number) =>
        run(() =>
            invoke<ModelsView>("remove_model_file", { id: m.id, slot, index: index ?? null }),
        );

    /** `commit = false` khi đang kéo (chỉ xem trước), `true` khi thả (lưu models.json). */
    const patch = (m: ModelView, change: Partial<ModelView>, commit: boolean) => {
        const next: ModelView = { ...m, ...change };
        setData((d) =>
            d ? { ...d, models: d.models.map((x) => (x.id === m.id ? next : x)) } : d,
        );
        invoke("update_model", { params: toParams(next), commit }).catch((e) => setError(String(e)));
    };

    /** Đổi xoay/lật của ảnh `key` (tên ô ảnh: "walk", "wave", "idle_2"...). */
    const patchLook = (m: ModelView, key: string, look: Look, commit: boolean) =>
        patch(m, { looks: { ...m.looks, [key]: look } }, commit);

    const addModel = () =>
        run(async () => {
            const view = await invoke<ModelsView>("add_model");
            setSel(Math.max(...view.models.map((m) => m.id)));
            return view;
        });

    const deleteModel = (m: ModelView) => {
        setConfirmDelete(false);
        void run(() => invoke<ModelsView>("delete_model", { id: m.id }));
    };

    const useNow = (m: ModelView) => run(() => invoke<ModelsView>("set_current_model", { id: m.id }));

    const url = (m: ModelView, path: string | null) => (path ? assetUrl(path, m.rev) : null);

    const nextIdle = model ? model.idleGifs.length + 1 : 1;
    const hasIdle = !!model && model.idleGifs.length > 0;

    const slotProps = (
        m: ModelView,
        slot: SlotKind,
        path: string | null,
        scaleKey: "scaleIdle" | "scaleWalk" | "scaleRoll" | "scalePuzzled" | "scaleAngry" | "scaleScare" | "scaleDrowsy" | "scaleSleep",
    ) => ({
        src: url(m, path),
        scale: m[scaleKey],
        look: lookOf(m, slot),
        onFile: (f: File) => void upload(m, slot, f),
        onRemove: () => void removeFile(m, slot),
        onScale: (v: number, commit: boolean) => patch(m, { [scaleKey]: v } as Partial<ModelView>, commit),
        onLook: (l: Look, commit: boolean) => patchLook(m, slot, l, commit),
    });

    /** Ô ảnh bổ sung (chào, nhảy, chóng mặt): scale lưu trong map `extraScales`. */
    const extraProps = (m: ModelView, key: ExtraKey) => ({
        label: EXTRA_LABELS[key].label,
        hint: EXTRA_LABELS[key].hint,
        kind: "gif" as const,
        src: url(m, m.extra?.[key] ?? null),
        scale: m.extraScales?.[key] ?? 1,
        look: lookOf(m, key),
        onFile: (f: File) => void upload(m, key, f),
        onRemove: () => void removeFile(m, key),
        onScale: (v: number, commit: boolean) =>
            patch(m, { extraScales: { ...m.extraScales, [key]: v } }, commit),
        onLook: (l: Look, commit: boolean) => patchLook(m, key, l, commit),
    });

    return (
        <>
            <PageHeader
                icon="character"
                title="Nhân vật"
                desc={`Kéo ảnh vào ô để thêm hoặc thay. PNG dùng khi đứng yên, GIF là ảnh động. Tối đa ${data.maxFileMb} MB mỗi ảnh.`}
            />

            <div className="mtabs" role="tablist">
                {data.models.map((m) => (
                    <button
                        key={m.id}
                        role="tab"
                        aria-selected={m.id === sel}
                        className={`${m.id === sel ? "on" : ""}${m.valid ? "" : " bad"}`}
                        title={m.valid ? displayModelName(m) : "Cần thêm ảnh PNG đứng yên để dùng nhân vật này"}
                        onClick={() => setSel(m.id)}
                    >
                        {m.isCurrent && <i className="dot" />}
                        {displayModelName(m)}
                        {m.valid ? "" : " ⚠"}
                    </button>
                ))}
                <button className="add" title="Thêm nhân vật" aria-label="Thêm nhân vật" onClick={() => void addModel()}>
                    <Icon name="plus" size={16} />
                </button>
            </div>

            {error && (
                <p className="merror" role="alert" onClick={() => setError("")} title="Bấm để đóng">
                    {error}
                </p>
            )}

            {model && (
                <>
                    {!model.valid && (
                        <p className="merror">
                            Nhân vật này chưa thể sử dụng vì thiếu ảnh PNG đứng yên. Hãy thêm ảnh vào ô “Đứng yên (PNG)”.
                        </p>
                    )}

                    <div className="cgrid cgrid-cols">
                    <div className="ccol">
                    <Card title="Hồ sơ">
                        <Row label="Tên hiển thị">
                            <TextField
                                label="Tên hiển thị"
                                value={displayModelName(model)}
                                maxLength={40}
                                onCommit={(name) => patch(model, { name }, true)}
                            />
                        </Row>
                        <Row label="Trạng thái" hint={model.isCurrent ? "Nhân vật đang được sử dụng." : undefined}>
                            <span className="mactions">
                                {model.isCurrent ? (
                                    <span className="mbadge">Đang dùng</span>
                                ) : (
                                    <button className="btn" disabled={!model.valid} onClick={() => void useNow(model)}>
                                        Dùng ngay
                                    </button>
                                )}
                                {confirmDelete ? (
                                    <span className="mconfirm">
                                        Xóa nhân vật “{displayModelName(model)}” và toàn bộ ảnh?
                                        <button className="btn danger" onClick={() => deleteModel(model)}>
                                            Xóa
                                        </button>
                                        <button className="btn" onClick={() => setConfirmDelete(false)}>
                                            Hủy
                                        </button>
                                    </span>
                                ) : (
                                    <button
                                        className="btn danger-ghost"
                                        disabled={!model.deletable}
                                        title={
                                            model.deletable
                                                ? "Xóa nhân vật này"
                                                : model.id === 1
                                                  ? "Không thể xóa nhân vật mặc định"
                                                  : "Không thể xóa nhân vật cuối cùng"
                                        }
                                        onClick={() => setConfirmDelete(true)}
                                    >
                                        Xóa nhân vật
                                    </button>
                                )}
                            </span>
                        </Row>
                    </Card>

                    <Card title="Kích thước" desc="Đổi kích thước nhân vật và ảnh của nhân vật này.">
                        <Row label="Kích thước nhân vật" hint={`Kích thước hiện tại: ${petBox}. Áp dụng cho mọi nhân vật.`}>
                            <Slider
                                label="Kích thước nhân vật"
                                min={24}
                                max={200}
                                step={2}
                                unit="px"
                                value={petSize}
                                onChange={onPetSize}
                            />
                        </Row>
                        <Row label="Kích thước ảnh chung" hint="Áp dụng cho tất cả ảnh của nhân vật này.">
                            <Slider
                                label="Kích thước ảnh chung"
                                min={SCALE_MIN_PCT}
                                max={SCALE_MAX_PCT}
                                step={1}
                                unit="%"
                                value={Math.round(model.scale * 100)}
                                onChange={(v, commit) => patch(model, { scale: v / 100 }, commit)}
                            />
                        </Row>
                    </Card>

                    </div>
                    <div className="ccol">
                    <Card
                        title="Góc nhìn"
                        desc="Áp dụng cho cả đi bộ, đu dây và các khả năng đặc biệt. Với ảnh nhìn nghiêng, chọn “Mặt bên” để nhân vật tự quay mặt theo hướng di chuyển, không đi lùi."
                    >
                        <ChoiceCards<WalkStyle>
                            label="Góc nhìn"
                            value={model.walkStyle ?? "front"}
                            onChange={(walkStyle) => patch(model, { walkStyle }, true)}
                            options={[
                                { value: "front", title: "Chính diện", desc: "Nhìn thẳng ra màn hình, không lật theo hướng di chuyển" },
                                { value: "side", title: "Mặt bên", desc: "Nhìn nghiêng, tự lật ảnh theo hướng di chuyển" },
                            ]}
                        />
                        {model.walkStyle === "side" && (
                            <Row
                                label="Ảnh gốc quay mặt sang trái"
                                hint="Áp dụng cho mọi ảnh. Bật nếu ảnh của bạn đang nhìn sang trái; tắt nếu ảnh nhìn sang phải."
                            >
                                <Toggle
                                    label="Ảnh gốc quay mặt sang trái"
                                    checked={model.sideFacesLeft ?? false}
                                    onChange={(sideFacesLeft) => patch(model, { sideFacesLeft }, true)}
                                />
                            </Row>
                        )}
                    </Card>
                    </div>
                    </div>

                    <Section
                        title="Hình cơ bản"
                        desc="Chỉ ảnh PNG đứng yên là bắt buộc; ảnh nào thiếu thì dùng ảnh PNG."
                    >
                        <div className="mgrid">
                            <SlotCard
                                label="Đứng yên (PNG)"
                                badge="Bắt buộc"
                                hint="Cần có ảnh này để sử dụng nhân vật. Cũng là ảnh dự phòng khi thiếu ảnh động."
                                kind="png"
                                {...slotProps(model, "idle_png", model.idlePng, "scaleIdle")}
                            />
                            <SlotCard
                                label="Đi bộ"
                                hint="Dùng khi nhân vật di chuyển hoặc đu dây tơ."
                                kind="gif"
                                {...slotProps(model, "walk", model.walk, "scaleWalk")}
                            />
                            <SlotCard
                                label="Lăn"
                                hint="Phát khi nhân vật bị ném."
                                kind="gif"
                                {...slotProps(model, "roll", model.roll, "scaleRoll")}
                            />
                        </div>
                    </Section>

                    <Section
                        title="Khả năng đặc biệt"
                        desc="Mỗi kỹ năng đặc biệt có sẵn một ảnh riêng. Bạn chọn kỹ năng nào ở mục Kỹ năng thì nhân vật tự dùng ảnh của kỹ năng đó, không cần thêm lại."
                    >
                        <div className="mgrid">
                            {(["swing", "teleport", "fly"] as const).map((s) => (
                                <SlotCard
                                    key={s}
                                    {...extraProps(model, SKILL_EXTRA[s])}
                                    badge={skill === s ? "Đang dùng" : undefined}
                                />
                            ))}
                        </div>
                    </Section>

                    <Section
                        title="Động tác khi đứng yên"
                        desc="Đứng yên đủ lâu thì chọn ngẫu nhiên một ảnh động, phát một lượt rồi về ảnh PNG. Xóa một ảnh thì các ảnh còn lại tự đánh số lại."
                    >
                        <Card>
                            <Row
                                label="Thời gian nghỉ giữa các động tác"
                                hint={hasIdle ? "Thời gian chờ được chọn ngẫu nhiên trong khoảng đã đặt." : "Thêm ít nhất một ảnh động để dùng."}
                                disabled={!hasIdle}
                            >
                                <span className="inline">
                                    <NumberField
                                        label="Chờ tối thiểu (giây)"
                                        min={WAIT_MIN_S}
                                        max={WAIT_MAX_S}
                                        step={0.5}
                                        decimals={1}
                                        disabled={!hasIdle}
                                        value={model.idleWaitMinS}
                                        onCommit={(lo) =>
                                            patch(model, { idleWaitMinS: lo, idleWaitMaxS: Math.max(model.idleWaitMaxS, lo) }, true)
                                        }
                                    />
                                    <span className="arrow">–</span>
                                    <NumberField
                                        label="Chờ tối đa (giây)"
                                        min={WAIT_MIN_S}
                                        max={WAIT_MAX_S}
                                        step={0.5}
                                        decimals={1}
                                        suffix="giây"
                                        disabled={!hasIdle}
                                        value={model.idleWaitMaxS}
                                        onCommit={(hi) =>
                                            patch(model, { idleWaitMaxS: hi, idleWaitMinS: Math.min(model.idleWaitMinS, hi) }, true)
                                        }
                                    />
                                </span>
                            </Row>
                            <Row
                                label="Phát lần lượt, không lặp lại"
                                hint="Bật để phát hết lượt các ảnh động rồi mới xáo lại. Tắt thì chọn ngẫu nhiên nhưng không lặp ngay ảnh vừa phát."
                                disabled={!hasIdle}
                            >
                                <Toggle
                                    label="Phát lần lượt, không lặp lại"
                                    checked={model.shuffle}
                                    disabled={!hasIdle}
                                    onChange={(shuffle) => patch(model, { shuffle }, true)}
                                />
                            </Row>
                        </Card>
                        {hasIdle && (
                            <div className="mgrid">
                                {model.idleGifs.map((path, i) => (
                                    <SlotCard
                                        key={`${model.id}-${i}`}
                                        label={`Động tác ${i + 1}`}
                                        kind="gif"
                                        src={url(model, path)}
                                        scale={model.idleGifScales[i] ?? 1}
                                        look={lookOf(model, `idle_${i + 1}`)}
                                        onLook={(l, commit) => patchLook(model, `idle_${i + 1}`, l, commit)}
                                        onFile={(f) => void upload(model, "idle_gif", f, i + 1)}
                                        onRemove={() => void removeFile(model, "idle_gif", i + 1)}
                                        onScale={(v, commit) =>
                                            patch(
                                                model,
                                                { idleGifScales: model.idleGifScales.map((s, j) => (j === i ? v : s)) },
                                                commit,
                                            )
                                        }
                                    />
                                ))}
                            </div>
                        )}
                        <AddIdle onFile={(f) => void upload(model, "idle_gif", f, nextIdle)} />
                    </Section>

                    <Section
                        title="Phản ứng"
                        desc="Khi bạn bấm vào, nhấc lên, hoặc cầm rồi quay vòng tròn."
                    >
                        <div className="mgrid">
                            <SlotCard
                                label="Ngạc nhiên"
                                hint="Phát khi bạn bấm vào nhân vật hoặc khi dây tơ từ trần bị đứt."
                                kind="gif"
                                {...slotProps(model, "puzzled", model.puzzled, "scalePuzzled")}
                            />
                            <SlotCard
                                label="Tức giận"
                                hint="Phát khi bạn bấm liên tiếp vào nhân vật hoặc khi dây tơ từ trần bị đứt."
                                kind="gif"
                                {...slotProps(model, "angry", model.angry, "scaleAngry")}
                            />
                            <SlotCard
                                label="Sợ hãi"
                                hint="Phát khi bạn nhấc hoặc kéo nhân vật lên bình thường. Nếu thiếu, dùng ảnh đứng yên."
                                kind="gif"
                                {...slotProps(model, "scare", model.scare, "scaleScare")}
                            />
                            <SlotCard {...extraProps(model, "dizzy")} />
                        </div>
                    </Section>

                    <Section
                        title="Chào hỏi"
                        desc="Phát khi mở ứng dụng hoặc khi bạn quay lại. Bật/tắt ở Hành vi."
                    >
                        <div className="mgrid">
                            <SlotCard {...extraProps(model, "wave")} />
                            <SlotCard {...extraProps(model, "jump")} />
                        </div>
                    </Section>

                    <Section
                        title="Giấc ngủ"
                        desc="Phát khi lâu không ai chạm hoặc vào ban đêm. Khi tỉnh dậy: Ngủ → Thức dậy → chào ngẫu nhiên. Bật/tắt ở Hành vi."
                    >
                        <div className="mgrid">
                            <SlotCard
                                label="Buồn ngủ"
                                hint="Phát 2 vòng khi lâu không có ai bấm hoặc kéo nhân vật, rồi chuyển sang ảnh Ngủ. Nếu thiếu, vào thẳng ảnh Ngủ; nếu không có, dùng ảnh đứng yên."
                                kind="gif"
                                {...slotProps(model, "drowsy", model.drowsy, "scaleDrowsy")}
                            />
                            <SlotCard
                                label="Ngủ"
                                hint="Phát khi nhân vật ngủ vào ban đêm. Nếu thiếu, dùng ảnh đứng yên."
                                kind="gif"
                                {...slotProps(model, "sleep", model.sleep, "scaleSleep")}
                            />
                            <SlotCard {...extraProps(model, "wake")} />
                            <FxCard
                                model={model}
                                src={url(model, model.sleep ?? model.idlePng)}
                                look={lookOf(model, model.sleep ? "sleep" : "idle_png")}
                                onChange={(change, commit) => patch(model, change, commit)}
                            />
                        </div>
                    </Section>
                </>
            )}
        </>
    );
}