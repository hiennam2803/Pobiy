import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
    assetUrl,
    chanceOf,
    formatPercent,
    toParams,
    type ModelView,
    type ModelsView,
    type SlotKind,
} from "./models";

const SCALE_MIN_PCT = 50;
const SCALE_MAX_PCT = 300;
const WAIT_MIN_S = 0.5;
const WAIT_MAX_S = 600;

const clamp = (v: number, a: number, b: number) => Math.min(Math.max(v, a), b);

interface SlotCardProps {
    label: string;
    hint?: string;
    kind: "png" | "gif";
    src: string | null;
    scale: number;
    onFile: (file: File) => void;
    onRemove?: () => void;
    onScale: (scale: number, commit: boolean) => void;
}

/** Một ô ảnh: kéo-thả hoặc bấm chọn file, xem trước chạy ngay, scale riêng, nút xóa ảnh. */
function SlotCard({ label, hint, kind, src, scale, onFile, onRemove, onScale }: SlotCardProps) {
    const [over, setOver] = useState(false);
    const input = useRef<HTMLInputElement>(null);
    const pct = Math.round(scale * 100);

    const take = (files: FileList | null) => {
        const f = files?.[0];
        if (f) onFile(f);
    };

    return (
        <div className="mslot">
            <div
                className={`mdrop${over ? " over" : ""}`}
                role="button"
                tabIndex={0}
                title={`Kéo thả hoặc bấm để chọn file ${kind.toUpperCase()}`}
                onClick={() => input.current?.click()}
                onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") input.current?.click();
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
                    <img src={src} alt={label} draggable={false} />
                ) : (
                    <span>Kéo thả hoặc bấm chọn {kind.toUpperCase()}</span>
                )}
            </div>
            <div className="minfo">
                <b>{label}</b>
                {hint && <span className="hint">{hint}</span>}
                <div className="sizerow">
                    <input
                        type="range"
                        min={SCALE_MIN_PCT}
                        max={SCALE_MAX_PCT}
                        step={5}
                        value={pct}
                        disabled={!src}
                        aria-label={`Scale ${label}`}
                        onChange={(e) => onScale(+e.target.value / 100, false)}
                        onPointerUp={(e) => onScale(+e.currentTarget.value / 100, true)}
                        onKeyUp={(e) => onScale(+e.currentTarget.value / 100, true)}
                    />
                    <b>{pct}%</b>
                </div>
                {src && onRemove && (
                    <button className="link" onClick={onRemove}>
                        Xóa ảnh
                    </button>
                )}
            </div>
            <input
                ref={input}
                type="file"
                hidden
                accept={kind === "png" ? ".png,image/png" : ".gif,image/gif"}
                onChange={(e) => {
                    take(e.target.files);
                    e.target.value = ""; // cho phép chọn lại đúng file đó
                }}
            />
        </div>
    );
}

/** Vùng thả/bấm để thêm một động tác đứng yên mới (idle_N+1.gif). */
function AddIdle({ nextNumber, onFile }: { nextNumber: number; onFile: (file: File) => void }) {
    const [over, setOver] = useState(false);
    const input = useRef<HTMLInputElement>(null);
    const take = (files: FileList | null) => {
        const f = files?.[0];
        if (f) onFile(f);
    };
    return (
        <>
            <button
                className={`wide madd${over ? " over" : ""}`}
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
                ＋ Thêm động tác (idle_{nextNumber}.gif)
            </button>
            <input
                ref={input}
                type="file"
                hidden
                accept=".gif,image/gif"
                onChange={(e) => {
                    take(e.target.files);
                    e.target.value = "";
                }}
            />
        </>
    );
}

export default function ModelSettings({ onBack }: { onBack: () => void }) {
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
                <button className="link" onClick={onBack}>← Quay lại</button>
                <p>{error || "Đang tải…"}</p>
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
                `File quá lớn (${(file.size / 1048576).toFixed(1)} MB), tối đa ${data.maxFileMb} MB.`,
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

    const chance = model ? chanceOf(data.models, model.id) : null;
    const nextIdle = model ? model.idleGifs.length + 1 : 1;

    const slotProps = (
        m: ModelView,
        slot: SlotKind,
        path: string | null,
        scaleKey: "scaleIdle" | "scaleWalk" | "scaleRoll" | "scalePuzzled" | "scaleAngry" | "scaleScare" | "scaleDrowsy" | "scaleSleep",
    ) => ({
        src: url(m, path),
        scale: m[scaleKey],
        onFile: (f: File) => void upload(m, slot, f),
        onRemove: () => void removeFile(m, slot),
        onScale: (v: number, commit: boolean) => patch(m, { [scaleKey]: v } as Partial<ModelView>, commit),
    });

    return (
        <>
            <button className="link" onClick={onBack}>← Quay lại</button>
            <h2>Mô hình nhân vật</h2>
            <p className="hint">
                Thay nhân vật bằng cách kéo-thả ảnh. Chỉ nhận <b>PNG</b> (đứng yên) và <b>GIF</b> (các
                động tác), mỗi file tối đa {data.maxFileMb} MB. Model mới chỉ cần 1 PNG là chạy được.
            </p>

            <div className="mtabs" role="tablist">
                {data.models.map((m) => (
                    <button
                        key={m.id}
                        role="tab"
                        aria-selected={m.id === sel}
                        className={`${m.id === sel ? "on" : ""}${m.valid ? "" : " bad"}`}
                        title={m.valid ? m.name : "Thiếu PNG đứng yên – chưa dùng được"}
                        onClick={() => setSel(m.id)}
                    >
                        {m.isCurrent ? "● " : ""}model_{m.id}
                        {m.valid ? "" : " ⚠"}
                    </button>
                ))}
                <button className="add" title="Thêm model mới" onClick={() => void addModel()}>
                    ＋
                </button>
            </div>

            {error && (
                <p className="merror" role="alert" onClick={() => setError("")}>
                    {error}
                </p>
            )}

            {model && (
                <>
                    {!model.valid && (
                        <p className="merror">
                            model_{model.id} chưa có PNG đứng yên nên chưa thể được chọn. Thả một file PNG vào
                            ô "Đứng yên".
                        </p>
                    )}

                    <div className="mhead">
                        <label className="mname">
                            Tên hiển thị
                            <input
                                type="text"
                                value={model.name}
                                maxLength={40}
                                onChange={(e) => patch(model, { name: e.target.value }, true)}
                            />
                        </label>
                        <div className="mactions">
                            {model.isCurrent ? (
                                <span className="mbadge">Đang dùng</span>
                            ) : (
                                <button
                                    className="link"
                                    disabled={!model.valid}
                                    onClick={() => void useNow(model)}
                                >
                                    Dùng ngay
                                </button>
                            )}
                            {confirmDelete ? (
                                <span className="mconfirm">
                                    Xóa model_{model.id} và toàn bộ ảnh?{" "}
                                    <button className="link danger" onClick={() => deleteModel(model)}>
                                        Xóa
                                    </button>{" "}
                                    <button className="link" onClick={() => setConfirmDelete(false)}>
                                        Hủy
                                    </button>
                                </span>
                            ) : (
                                <button
                                    className="link danger"
                                    disabled={!model.deletable}
                                    title={
                                        model.deletable
                                            ? "Xóa model này"
                                            : model.id === 1
                                              ? "model_1 là mặc định, không xóa được"
                                              : "Không xóa model cuối cùng"
                                    }
                                    onClick={() => setConfirmDelete(true)}
                                >
                                    Xóa model
                                </button>
                            )}
                        </div>
                    </div>

                    <h2>Tỷ lệ xuất hiện</h2>
                    <div className="sizerow">
                        <label htmlFor="model-weight">Trọng số</label>
                        <input
                            id="model-weight"
                            className="mnum"
                            type="number"
                            min={0}
                            max={10000}
                            step={1}
                            value={model.weight}
                            onChange={(e) =>
                                patch(model, { weight: clamp(Math.round(+e.target.value || 0), 0, 10000) }, true)
                            }
                        />
                        <b>{chance === null ? "—" : formatPercent(chance)}</b>
                    </div>
                    <p className="hint">
                        % = trọng số / tổng trọng số các model hợp lệ. Trọng số 0 thì không bao giờ được chọn
                        (trừ khi tất cả đều 0). Chọn ngẫu nhiên khi mở app và mỗi lần bấm "Hiện POBIY" ở tray.
                    </p>

                    <h2>Kích thước model</h2>
                    <div className="sizerow">
                        <label htmlFor="model-scale">Scale chung</label>
                        <input
                            id="model-scale"
                            type="range"
                            min={SCALE_MIN_PCT}
                            max={SCALE_MAX_PCT}
                            step={5}
                            value={Math.round(model.scale * 100)}
                            onChange={(e) => patch(model, { scale: +e.target.value / 100 }, false)}
                            onPointerUp={(e) => patch(model, { scale: +e.currentTarget.value / 100 }, true)}
                            onKeyUp={(e) => patch(model, { scale: +e.currentTarget.value / 100 }, true)}
                        />
                        <b>{Math.round(model.scale * 100)}%</b>
                    </div>
                    <p className="hint">
                        Scale cuối = "Kích thước pet" × scale chung × scale riêng của từng ảnh (50%–300%).
                    </p>

                    <h2>Đứng yên</h2>
                    <SlotCard
                        label="Đứng yên (PNG)"
                        hint="Bắt buộc. Cũng là hình dự phòng khi thiếu GIF."
                        kind="png"
                        {...slotProps(model, "idle_png", model.idlePng, "scaleIdle")}
                    />

                    <h2>Động tác đứng yên</h2>
                    {model.idleGifs.map((path, i) => (
                        <SlotCard
                            key={`${model.id}-${i}`}
                            label={`idle_${i + 1}.gif`}
                            kind="gif"
                            src={url(model, path)}
                            scale={model.idleGifScales[i] ?? 1}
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
                    <AddIdle
                        nextNumber={nextIdle}
                        onFile={(f) => void upload(model, "idle_gif", f, nextIdle)}
                    />
                    <p className="hint">
                        Xóa một động tác thì các động tác sau tự đánh số lại liên tục. Mỗi lần chạy đúng 1 vòng
                        GIF rồi quay về PNG.
                    </p>
                    <div className="sizerow">
                        <label htmlFor="idle-min">Chờ giữa 2 lần</label>
                        <input
                            id="idle-min"
                            className="mnum"
                            type="number"
                            min={WAIT_MIN_S}
                            max={WAIT_MAX_S}
                            step={0.5}
                            value={model.idleWaitMinS}
                            onChange={(e) => {
                                const lo = clamp(+e.target.value || WAIT_MIN_S, WAIT_MIN_S, WAIT_MAX_S);
                                patch(model, { idleWaitMinS: lo, idleWaitMaxS: Math.max(model.idleWaitMaxS, lo) }, true);
                            }}
                        />
                        <span>–</span>
                        <input
                            id="idle-max"
                            className="mnum"
                            type="number"
                            min={WAIT_MIN_S}
                            max={WAIT_MAX_S}
                            step={0.5}
                            aria-label="Chờ tối đa (giây)"
                            value={model.idleWaitMaxS}
                            onChange={(e) => {
                                const hi = clamp(+e.target.value || WAIT_MIN_S, WAIT_MIN_S, WAIT_MAX_S);
                                patch(model, { idleWaitMaxS: hi, idleWaitMinS: Math.min(model.idleWaitMinS, hi) }, true);
                            }}
                        />
                        <b>giây</b>
                    </div>
                    <label className="check">
                        <input
                            type="checkbox"
                            checked={model.shuffle}
                            onChange={(e) => patch(model, { shuffle: e.target.checked }, true)}
                        />
                        Túi xáo: mỗi động tác ra đủ một lượt rồi mới xáo lại
                    </label>

                    <h2>Đi</h2>
                    <SlotCard
                        label="Đi (walk.gif)"
                        hint="Cũng dùng khi đu tơ. Thiếu thì đứng yên bằng PNG."
                        kind="gif"
                        {...slotProps(model, "walk", model.walk, "scaleWalk")}
                    />
                    <h2>Lăn</h2>
                    <SlotCard
                        label="Lăn (roll.gif)"
                        hint="Khi bị ném. Thiếu thì dùng PNG."
                        kind="gif"
                        {...slotProps(model, "roll", model.roll, "scaleRoll")}
                    />
                    <h2>Dây trần bị đứt</h2>
                    <SlotCard
                        label="Ngạc nhiên (puzzled.gif)"
                        hint="Thiếu thì dùng PNG."
                        kind="gif"
                        {...slotProps(model, "puzzled", model.puzzled, "scalePuzzled")}
                    />
                    <SlotCard
                        label="Tức giận (angry.gif)"
                        hint="Thiếu thì dùng PNG."
                        kind="gif"
                        {...slotProps(model, "angry", model.angry, "scaleAngry")}
                    />
                    <h2>Bị nhấc lên</h2>
                    <SlotCard
                        label="Sợ hãi (scare.gif)"
                        hint="Chạy khi bạn cầm/nhấc pet lên. Thiếu thì pet đứng yên như cũ."
                        kind="gif"
                        {...slotProps(model, "scare", model.scare, "scaleScare")}
                    />
                    <h2>Giấc ngủ</h2>
                    <SlotCard
                        label="Buồn ngủ (drowsy.gif)"
                        hint="Chạy khi lâu không ai chạm vào pet. Thiếu thì dùng ảnh Ngủ, không có nữa thì đứng yên."
                        kind="gif"
                        {...slotProps(model, "drowsy", model.drowsy, "scaleDrowsy")}
                    />
                    <SlotCard
                        label="Ngủ (sleep.gif)"
                        hint="Chạy khi ngủ ban đêm. Thiếu thì pet vẫn nằm yên bằng ảnh đứng yên."
                        kind="gif"
                        {...slotProps(model, "sleep", model.sleep, "scaleSleep")}
                    />
                </>
            )}
        </>
    );
}
