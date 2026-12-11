import { useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import {
    assetUrl,
    lookOf,
    lookTransform,
    percentOf,
    facingFlip,
    swingFacing,
    swingRotation,
    type ModelView,
} from "../../../lib/models";
import { Slider } from "../../../components/ui";

type Change = (change: Partial<ModelView>, commit: boolean) => void;

// Khớp SKILL_FX_OFFSET_MAX bên Rust (% cạnh ảnh).
const ANCHOR_MAX = 100;
const clampAnchor = (v: number) => Math.max(-ANCHOR_MAX, Math.min(ANCHOR_MAX, Math.round(v * 2) / 2));

/** Chỗ sợi tơ dính vào nhân vật khi chưa chỉnh: giữa ngang, cao 43% cửa sổ (khớp `pet_y` bên Rust). */
const ANCHOR_HOME = { x: 50, y: 43 };

interface AnchorCardProps {
    model: ModelView;
    onChange: Change;
}

/**
 * Tùy chỉnh hiệu ứng của đu dây: dời chỗ sợi tơ dính vào nhân vật (điểm neo phía nhân vật).
 * Bản xem trước dựng y hệt lúc đu ngoài màn hình (cùng ảnh, cùng góc xoay, cùng lật theo hướng đu, cùng `percentOf`)
 * nên điểm tơ hiện ở đâu ở đây thì ngoài màn hình cũng đúng chỗ đó. Kéo chấm tròn hoặc dùng thanh trượt.
 */
export function SwingAnchorCard({ model, onChange }: AnchorCardProps) {
    const [dir, setDir] = useState<1 | -1>(1);
    const stageRef = useRef<HTMLDivElement>(null);
    const ax = model.swingAnchorX ?? 0;
    const ay = model.swingAnchorY ?? 0;
    const side = model.walkStyle === "side"; // góc nhìn dùng chung với đi bộ

    const hasImg = !!model.extra?.sk_swing;
    const path = model.extra?.sk_swing ?? model.idlePng;
    const src = path ? assetUrl(path, model.rev) : null;
    const percent = percentOf(model, hasImg ? (model.extraScales?.sk_swing ?? 1) : model.scaleIdle);
    const rotation = swingRotation(model);
    const flip = facingFlip(model, swingFacing(model, dir));
    // góc nhìn "mặt bên": dời ngang tính theo hướng nhân vật nhìn nên lật cùng hướng đu
    const mirror = side && dir < 0 ? -1 : 1;
    const frac = percent / 100;
    const hx = ANCHOR_HOME.x + ax * frac * mirror;
    const hy = ANCHOR_HOME.y - ay * frac;

    const grab = (e: ReactPointerEvent<SVGCircleElement>) => {
        const stage = stageRef.current;
        if (!stage) return;
        e.preventDefault();
        const boxPx = stage.getBoundingClientRect().width * frac;
        if (boxPx <= 0) return;
        const sx = e.clientX;
        const sy = e.clientY;
        const at = (ev: PointerEvent): Partial<ModelView> => ({
            swingAnchorX: clampAnchor(ax + (((ev.clientX - sx) / boxPx) * 100) * mirror),
            swingAnchorY: clampAnchor(ay - ((ev.clientY - sy) / boxPx) * 100),
        });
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
        <div className="mslot fxslot more">
            <div className="fxleft">
                <div className="fx-stage" ref={stageRef} title="Kéo chấm tròn để đặt chỗ sợi tơ dính vào nhân vật">
                    {src && (
                        <div className="fxp-sprite" style={{ rotate: `${rotation}deg`, scale: `${flip} 1` }}>
                            <img
                                src={src}
                                alt=""
                                draggable={false}
                                style={{
                                    width: `${percent}%`,
                                    height: `${percent}%`,
                                    transform: lookTransform(lookOf(model, hasImg ? "sk_swing" : "idle_png")),
                                }}
                            />
                        </div>
                    )}
                    <svg className="fx-web" viewBox="0 0 100 100" aria-hidden="true">
                        <line
                            x1={hx}
                            y1={hy}
                            x2={hx}
                            y2={0}
                            stroke={model.webColor}
                            strokeWidth={model.webThickness}
                            strokeOpacity={model.webOpacity}
                            vectorEffect="non-scaling-stroke"
                        />
                        <circle className="fx-handle" cx={hx} cy={hy} r={3.4} onPointerDown={grab} />
                    </svg>
                </div>
                {side && (
                    <div className="fxdirs" role="group" aria-label="Xem trước khi nhân vật đu về hướng">
                        <button
                            type="button"
                            className={`btn mflip${dir === -1 ? " on" : ""}`}
                            aria-pressed={dir === -1}
                            onClick={() => setDir(-1)}
                        >
                            ← Trái
                        </button>
                        <button
                            type="button"
                            className={`btn mflip${dir === 1 ? " on" : ""}`}
                            aria-pressed={dir === 1}
                            onClick={() => setDir(1)}
                        >
                            Phải →
                        </button>
                    </div>
                )}
            </div>
            <div className="minfo">
                <div className="minfo-top">
                    <b>Điểm neo sợi tơ</b>
                </div>
                <p className="fxhelp fxhelp-flush">
                    Chỗ sợi tơ dính vào nhân vật khi đu dây. Chỉ đổi chỗ vẽ sợi tơ, không đổi cách nhân vật đu.
                </p>
                <div className="fxfields">
                    <div className="mrow">
                        <span className="mrow-label fx">Ngang</span>
                        <Slider
                            label="Vị trí ngang của điểm neo sợi tơ"
                            min={-ANCHOR_MAX}
                            max={ANCHOR_MAX}
                            step={1}
                            unit="%"
                            value={Math.round(ax)}
                            onChange={(v, commit) => onChange({ swingAnchorX: v }, commit)}
                        />
                    </div>
                    <div className="mrow">
                        <span className="mrow-label fx">Dọc</span>
                        <Slider
                            label="Vị trí dọc của điểm neo sợi tơ"
                            min={-ANCHOR_MAX}
                            max={ANCHOR_MAX}
                            step={1}
                            unit="%"
                            value={Math.round(ay)}
                            onChange={(v, commit) => onChange({ swingAnchorY: v }, commit)}
                        />
                    </div>
                    <p className="fxhelp">
                        Tính theo % cạnh ảnh đu dây; Dọc dương là lên trên.
                        {side && " Góc nhìn Mặt bên: Ngang dương là về phía nhân vật đang nhìn."}
                    </p>
                    <div className="mrow">
                        <span className="mrow-label fx" />
                        <button
                            type="button"
                            className="btn mflip"
                            disabled={ax === 0 && ay === 0}
                            onClick={() => onChange({ swingAnchorX: 0, swingAnchorY: 0 }, true)}
                        >
                            Đặt về mặc định
                        </button>
                    </div>
                </div>
            </div>
        </div>
    );
}