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
import { Card, ChoiceCards, ColorField, Icon, NumberField, PageHeader, Row, Slider, TextField, Toggle } from "./ui";
import WebPreview from "./WebPreview";
import { OPACITY_MAX, OPACITY_MIN, THICKNESS_MAX, THICKNESS_MIN, WEB_SHAPES, WEB_SWATCHES, type WebShape } from "./webStyle";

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
                title={`Kéo thả hoặc bấm để chọn file ${kind.toUpperCase()}`}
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
                    label={`Scale ${label}`}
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
                <Icon name="plus" size={16} /> Thêm động tác (idle_{nextNumber}.gif)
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
            <PageHeader
                title="Nhân vật"
                desc={`Thay nhân vật bằng cách kéo-thả ảnh. Chỉ nhận PNG (đứng yên) và GIF (các động tác), mỗi file tối đa ${data.maxFileMb} MB. Model mới chỉ cần 1 PNG là chạy được.`}
            />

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
                        {m.isCurrent && <i className="dot" />}
                        model_{m.id}
                        {m.valid ? "" : " ⚠"}
                    </button>
                ))}
                <button className="add" title="Thêm model mới" aria-label="Thêm model mới" onClick={() => void addModel()}>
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
                            model_{model.id} chưa có PNG đứng yên nên chưa thể được chọn. Thả một file PNG vào
                            ô "Đứng yên".
                        </p>
                    )}

                    <Card>
                        <Row label="Tên hiển thị">
                            <TextField
                                label="Tên hiển thị"
                                value={model.name}
                                maxLength={40}
                                onCommit={(name) => patch(model, { name }, true)}
                            />
                        </Row>
                        <Row label="Trạng thái" hint={model.isCurrent ? "Pet đang dùng model này" : undefined}>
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
                                        Xóa model_{model.id} và toàn bộ ảnh?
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
                            </span>
                        </Row>
                    </Card>

                    <Card
                        title="Tỷ lệ xuất hiện"
                        desc={'% = trọng số / tổng trọng số các model hợp lệ. Trọng số 0 thì không bao giờ được chọn (trừ khi tất cả đều 0). Chọn ngẫu nhiên khi mở app và mỗi lần bấm "Hiện POBIY" ở khay hệ thống.'}
                    >
                        <Row label="Trọng số" hint={chance === null ? "Model chưa hợp lệ" : undefined}>
                            <span className="inline">
                                <NumberField
                                    label="Trọng số"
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
                        desc={'Scale cuối = "Kích thước pet" × scale chung × scale riêng của từng ảnh (50%–300%).'}
                    >
                        <Row label="Kích thước pet" hint={`Cửa sổ hiện ${petBox}. Áp dụng cho mọi model.`}>
                            <Slider
                                label="Kích thước pet"
                                min={24}
                                max={200}
                                step={2}
                                unit="px"
                                value={petSize}
                                onChange={onPetSize}
                            />
                        </Row>
                        <Row label="Scale chung" hint="Riêng cho model này">
                            <Slider
                                label="Scale chung"
                                min={SCALE_MIN_PCT}
                                max={SCALE_MAX_PCT}
                                step={5}
                                unit="%"
                                value={Math.round(model.scale * 100)}
                                onChange={(v, commit) => patch(model, { scale: v / 100 }, commit)}
                            />
                        </Row>
                    </Card>

                    <Card
                        title="Sợi tơ"
                        desc="Kiểu dây của model này khi đu tơ, thả tơ hoặc bắn tơ. Chỉ thấy khi kỹ năng Đu tơ đang được chọn."
                    >
                        <WebPreview
                            color={model.webColor}
                            thickness={model.webThickness}
                            opacity={model.webOpacity}
                            shape={model.webShape}
                        />
                        <Row label="Màu tơ">
                            <ColorField
                                label="Màu tơ"
                                value={model.webColor}
                                swatches={WEB_SWATCHES}
                                onChange={(webColor, commit) => patch(model, { webColor }, commit)}
                            />
                        </Row>
                        <Row label="Độ dày">
                            <Slider
                                label="Độ dày tơ"
                                min={THICKNESS_MIN}
                                max={THICKNESS_MAX}
                                step={0.5}
                                unit="px"
                                value={model.webThickness}
                                onChange={(webThickness, commit) => patch(model, { webThickness }, commit)}
                            />
                        </Row>
                        <Row label="Độ đậm" hint="Thấp hơn thì tơ mờ hơn">
                            <Slider
                                label="Độ đậm tơ"
                                min={Math.round(OPACITY_MIN * 100)}
                                max={Math.round(OPACITY_MAX * 100)}
                                step={5}
                                unit="%"
                                value={Math.round(model.webOpacity * 100)}
                                onChange={(v, commit) => patch(model, { webOpacity: v / 100 }, commit)}
                            />
                        </Row>
                        <div className="web-shape-pick">
                            <span className="row-label">Hình dáng</span>
                            <ChoiceCards<WebShape>
                                label="Hình dáng sợi tơ"
                                value={model.webShape}
                                onChange={(webShape) => patch(model, { webShape }, true)}
                                options={WEB_SHAPES}
                            />
                        </div>
                    </Card>

                    <h2 className="group-title">Ảnh đứng yên</h2>
                    <SlotCard
                        label="Đứng yên (PNG)"
                        hint="Bắt buộc. Cũng là hình dự phòng khi thiếu GIF."
                        kind="png"
                        {...slotProps(model, "idle_png", model.idlePng, "scaleIdle")}
                    />

                    <h2 className="group-title">Động tác đứng yên</h2>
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
                    <AddIdle nextNumber={nextIdle} onFile={(f) => void upload(model, "idle_gif", f, nextIdle)} />
                    <Card desc="Xóa một động tác thì các động tác sau tự đánh số lại liên tục. Mỗi lần chạy đúng 1 vòng GIF rồi quay về PNG.">
                        <Row label="Chờ giữa 2 lần" hint="Khoảng ngẫu nhiên giữa hai lần làm động tác">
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
                        <Row label="Túi xáo" hint="Mỗi động tác ra đủ một lượt rồi mới xáo lại">
                            <Toggle
                                label="Túi xáo"
                                checked={model.shuffle}
                                onChange={(shuffle) => patch(model, { shuffle }, true)}
                            />
                        </Row>
                    </Card>

                    <h2 className="group-title">Di chuyển</h2>
                    <SlotCard
                        label="Đi (walk.gif)"
                        hint="Cũng dùng khi đu tơ. Thiếu thì đứng yên bằng PNG."
                        kind="gif"
                        {...slotProps(model, "walk", model.walk, "scaleWalk")}
                    />
                    <SlotCard
                        label="Lăn (roll.gif)"
                        hint="Khi bị ném. Thiếu thì dùng PNG."
                        kind="gif"
                        {...slotProps(model, "roll", model.roll, "scaleRoll")}
                    />

                    <h2 className="group-title">Phản ứng</h2>
                    <SlotCard
                        label="Ngạc nhiên (puzzled.gif)"
                        hint="Khi bị bấm và khi dây trần bị đứt. Thiếu thì dùng PNG."
                        kind="gif"
                        {...slotProps(model, "puzzled", model.puzzled, "scalePuzzled")}
                    />
                    <SlotCard
                        label="Tức giận (angry.gif)"
                        hint="Khi bị bấm dồn dập và khi dây trần bị đứt. Thiếu thì dùng PNG."
                        kind="gif"
                        {...slotProps(model, "angry", model.angry, "scaleAngry")}
                    />
                    <SlotCard
                        label="Sợ hãi (scare.gif)"
                        hint="Chạy khi bạn cầm/nhấc pet lên. Thiếu thì pet đứng yên như cũ."
                        kind="gif"
                        {...slotProps(model, "scare", model.scare, "scaleScare")}
                    />

                    <h2 className="group-title">Giấc ngủ</h2>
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
