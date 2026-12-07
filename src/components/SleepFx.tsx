import "../styles/sleepfx.css";

/** Chữ "Z z z" bay lên ở góc trên bên phải khung cha (khung cha cần `position: relative; container-type: size`).
 *  Dùng chung cho cửa sổ nhân vật và bản xem trước trong cài đặt. `size` = 1 là 100%. */
export default function SleepFx({ size = 1 }: { size?: number }) {
    return (
        <div className="sleepfx" style={{ "--fx": size } as React.CSSProperties} aria-hidden="true">
            <span>Z</span>
            <span>z</span>
            <span>z</span>
        </div>
    );
}
