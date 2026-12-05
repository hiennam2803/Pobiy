import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
    assetUrl,
    chanceOf,
    displayModelName,
    formatPercent,
    toParams,
    type ModelView,
    type ModelsView,
    type SlotKind,
} from "../../lib/models";
import { Card, Icon, NumberField, PageHeader, Row, Slider, TextField, Toggle } from "../../components/ui";

const SCALE_MIN_PCT = 50;
const SCALE_MAX_PCT = 300;
const WAIT_MIN_S = 0.5;
const WAIT_MAX_S = 600;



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
        <div className={`mslot${src ? "" : " empty"}`}>
            <div
                className={`mdrop${over ? " over" : ""}`}
                role="button"
                tabIndex={0}
                title={`Kéo ảnh vào đây hoặc bấm để chọn ảnh ${kind.toUpperCase()}`}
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
                    <img src={src} alt={label} draggable={false} />
                ) : (
                    <span>
                        <Icon name="plus" size={20} />
                        {kind.toUpperCase()}
                    </span>
                )}
            </div>
            <div className="minfo">
                <div className="minfo-top">
                    <b>{label}</b>
                    {src && onRemove && (
                        <button className="link danger" onClick={onRemove}>
                            Xóa ảnh
                        </button>
                    )}
                </div>
                {hint && <span className="row-hint">{hint}</span>}
                <Slider
                    label={`Cỡ ảnh ${label}`}
                    min={SCALE_MIN_PCT}
                    max={SCALE_MAX_PCT}
                    step={5}
                    unit="%"
                    value={pct}
                    disabled={!src}
                    onChange={(v, commit) => onScale(v / 100, commit)}
                />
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
                <Icon name="plus" size={16} /> Thêm ảnh động khi đứng yên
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

interface ModelSettingsProps {
    petSize: number;
    petBox: string;
    onPetSize: (size: number, commit: boolean) => void;
}

export default function ModelSettings({ petSize, petBox, onPetSize }: ModelSettingsProps) {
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
                <PageHeader title="Nhân vật" />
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
            <PageHeader
                title="Nhân vật"
                desc={`Kéo ảnh vào ô tương ứng để thêm hoặc thay ảnh. Ảnh PNG dùng khi nhân vật đứng yên; ảnh GIF là ảnh động. Mỗi ảnh tối đa ${data.maxFileMb} MB.`}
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

                    <Card>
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

                    <Card
                        title="Cơ hội xuất hiện"
                        desc={'Ứng dụng chọn nhân vật ngẫu nhiên khi khởi động hoặc khi bạn chọn “Hiện POBIY” từ biểu tượng cạnh đồng hồ. Mức ưu tiên càng cao, nhân vật càng dễ xuất hiện. Đặt về 0 để không chọn nhân vật này; nếu tất cả đều bằng 0, các nhân vật có ảnh PNG đứng yên sẽ có cơ hội như nhau.'}
                    >
                        <Row label="Mức ưu tiên" hint={chance === null ? "Thêm ảnh PNG đứng yên trước để sử dụng nhân vật này." : undefined}>
                            <span className="inline">
                                <NumberField
                                    label="Mức ưu tiên"
                                    min={0}
                                    max={10000}
                                    value={model.weight}
                                    onCommit={(weight) => patch(model, { weight }, true)}
                                />
                                <b className="chance">{chance === null ? "—" : formatPercent(chance)}</b>
                            </span>
                        </Row>
                    </Card>

                    <Card
                        title="Kích thước"
                        desc="Dùng các thanh bên dưới để thay đổi kích thước nhân vật và từng ảnh."
                    >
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
                                step={5}
                                unit="%"
                                value={Math.round(model.scale * 100)}
                                onChange={(v, commit) => patch(model, { scale: v / 100 }, commit)}
                            />
                        </Row>
                    </Card>

                    <h2 className="group-title">Ảnh đứng yên</h2>
                    <SlotCard
                        label="Đứng yên (PNG)"
                        hint="Cần có ảnh này để sử dụng nhân vật. Ảnh PNG cũng được dùng khi thiếu ảnh động."
                        kind="png"
                        {...slotProps(model, "idle_png", model.idlePng, "scaleIdle")}
                    />

                    <h2 className="group-title">Ảnh động khi đứng yên</h2>
                    {model.idleGifs.map((path, i) => (
                        <SlotCard
                            key={`${model.id}-${i}`}
                            label={`Ảnh động ${i + 1}`}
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
                    <AddIdle onFile={(f) => void upload(model, "idle_gif", f, nextIdle)} />
                    <Card desc="Mỗi ảnh động phát một lượt rồi quay lại ảnh đứng yên. Khi xóa một ảnh, các ảnh còn lại sẽ tự được đánh số lại.">
                        <Row label="Thời gian nghỉ giữa các ảnh động" hint="Thời gian chờ sẽ được chọn ngẫu nhiên trong khoảng đã đặt.">
                            <span className="inline">
                                <NumberField
                                    label="Chờ tối thiểu (giây)"
                                    min={WAIT_MIN_S}
                                    max={WAIT_MAX_S}
                                    step={0.5}
                                    decimals={1}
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
                                    value={model.idleWaitMaxS}
                                    onCommit={(hi) =>
                                        patch(model, { idleWaitMaxS: hi, idleWaitMinS: Math.min(model.idleWaitMinS, hi) }, true)
                                    }
                                />
                            </span>
                        </Row>
                        <Row label="Phát theo thứ tự ngẫu nhiên" hint="Bật để lần lượt phát ngẫu nhiên các ảnh động mà không lặp lại cho đến khi phát hết.">
                            <Toggle
                                label="Phát theo thứ tự ngẫu nhiên"
                                checked={model.shuffle}
                                onChange={(shuffle) => patch(model, { shuffle }, true)}
                            />
                        </Row>
                    </Card>

                    <h2 className="group-title">Di chuyển</h2>
                    <SlotCard
                        label="Đi bộ"
                        hint="Dùng khi nhân vật di chuyển hoặc đu dây tơ. Nếu thiếu, dùng ảnh đứng yên."
                        kind="gif"
                        {...slotProps(model, "walk", model.walk, "scaleWalk")}
                    />
                    <SlotCard
                        label="Lăn"
                        hint="Phát khi nhân vật bị ném. Nếu thiếu, dùng ảnh đứng yên."
                        kind="gif"
                        {...slotProps(model, "roll", model.roll, "scaleRoll")}
                    />

                    <h2 className="group-title">Phản ứng</h2>
                    <SlotCard
                        label="Ngạc nhiên"
                        hint="Phát khi bạn bấm vào nhân vật hoặc khi dây tơ từ trần bị đứt. Nếu thiếu, dùng ảnh đứng yên."
                        kind="gif"
                        {...slotProps(model, "puzzled", model.puzzled, "scalePuzzled")}
                    />
                    <SlotCard
                        label="Tức giận"
                        hint="Phát khi bạn bấm liên tiếp vào nhân vật hoặc khi dây tơ từ trần bị đứt. Nếu thiếu, dùng ảnh đứng yên."
                        kind="gif"
                        {...slotProps(model, "angry", model.angry, "scaleAngry")}
                    />
                    <SlotCard
                        label="Sợ hãi"
                        hint="Phát khi bạn kéo hoặc nhấc nhân vật. Nếu thiếu, dùng ảnh đứng yên."
                        kind="gif"
                        {...slotProps(model, "scare", model.scare, "scaleScare")}
                    />

                    <h2 className="group-title">Giấc ngủ</h2>
                    <SlotCard
                        label="Buồn ngủ"
                        hint="Phát khi lâu không có ai bấm hoặc kéo nhân vật. Nếu thiếu, dùng ảnh động Ngủ; nếu không có, dùng ảnh đứng yên."
                        kind="gif"
                        {...slotProps(model, "drowsy", model.drowsy, "scaleDrowsy")}
                    />
                    <SlotCard
                        label="Ngủ"
                        hint="Phát khi nhân vật ngủ vào ban đêm. Nếu thiếu, dùng ảnh đứng yên."
                        kind="gif"
                        {...slotProps(model, "sleep", model.sleep, "scaleSleep")}
                    />
                </>
            )}
        </>
    );
}
