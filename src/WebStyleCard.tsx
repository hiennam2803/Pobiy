import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { toParams, type ModelView, type ModelsView } from "./models";
import { Card, ChoiceCards, ColorField, Row, Slider } from "./ui";
import WebPreview from "./WebPreview";
import { OPACITY_MAX, OPACITY_MIN, THICKNESS_MAX, THICKNESS_MIN, WEB_SHAPES, WEB_SWATCHES, type WebShape } from "./webStyle";

/**
 * Màu / độ dày / độ đậm / hình dáng sợi tơ. Kiểu tơ lưu riêng cho từng model (models.json),
 * nên có thanh chọn model ngay trong thẻ; mặc định là model pet đang dùng.
 */
export default function WebStyleCard() {
    const [models, setModels] = useState<ModelView[] | null>(null);
    const [sel, setSel] = useState<number | null>(null);
    const [error, setError] = useState("");

    useEffect(() => {
        invoke<ModelsView>("list_models")
            .then((v) => {
                setModels(v.models);
                setSel(v.current ?? v.models[0]?.id ?? null);
            })
            .catch((e) => setError(String(e)));
    }, []);

    // Tray "Hiện POBIY" random lại model → cập nhật dấu "đang dùng"
    useEffect(() => {
        let dead = false;
        let un: (() => void) | undefined;
        listen<number | null>("models-changed", (e) =>
            setModels((list) => list?.map((m) => ({ ...m, isCurrent: m.id === e.payload })) ?? list),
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

    if (!models) {
        return (
            <Card title="Sợi tơ">
                <p className={error ? "merror" : "note"}>{error || "Đang tải…"}</p>
            </Card>
        );
    }

    const model = models.find((m) => m.id === sel) ?? models[0] ?? null;
    if (!model) return null;

    /** `commit = false` khi đang kéo (chỉ xem trước), `true` khi thả (lưu models.json). */
    const patch = (change: Partial<ModelView>, commit: boolean) => {
        const next: ModelView = { ...model, ...change };
        setModels((list) => list?.map((x) => (x.id === model.id ? next : x)) ?? list);
        invoke("update_model", { params: toParams(next), commit }).catch((e) => setError(String(e)));
    };

    return (
        <Card
            title="Sợi tơ"
            desc="Kiểu dây khi đu tơ, thả tơ hoặc bắn tơ. Mỗi nhân vật có kiểu tơ riêng."
        >
            {models.length > 1 && (
                <div className="mtabs" role="tablist" aria-label="Chọn nhân vật để chỉnh tơ">
                    {models.map((m) => (
                        <button
                            key={m.id}
                            role="tab"
                            aria-selected={m.id === model.id}
                            className={m.id === model.id ? "on" : ""}
                            title={m.name}
                            onClick={() => setSel(m.id)}
                        >
                            {m.isCurrent && <i className="dot" />}
                            {m.name || `model_${m.id}`}
                        </button>
                    ))}
                </div>
            )}

            {error && (
                <p className="merror" role="alert" onClick={() => setError("")} title="Bấm để đóng">
                    {error}
                </p>
            )}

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
                    onChange={(webColor, commit) => patch({ webColor }, commit)}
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
                    onChange={(webThickness, commit) => patch({ webThickness }, commit)}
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
                    onChange={(v, commit) => patch({ webOpacity: v / 100 }, commit)}
                />
            </Row>
            <div className="web-shape-pick">
                <span className="row-label">Hình dáng</span>
                <ChoiceCards<WebShape>
                    label="Hình dáng sợi tơ"
                    value={model.webShape}
                    onChange={(webShape) => patch({ webShape }, true)}
                    options={WEB_SHAPES}
                />
            </div>
        </Card>
    );
}
