import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";

interface SwingLine {
  anchorX: number;
  anchorY: number;
  petX: number;
  petY: number;
}

export default function SwingOverlay() {
  const [line, setLine] = useState<SwingLine | null>(null);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    listen<SwingLine>("swing-line", (event) => setLine(event.payload))
      .then((stop) => {
        if (cancelled) {
          stop();
        } else {
          unlisten = stop;
        }
      })
      .catch((error) => console.error("Không nghe được sự kiện sợi tơ", error));

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  return (
    <svg className="swing-overlay" aria-hidden="true">
      {line && (
        <line
          className="swing-web"
          x1={line.anchorX}
          y1={line.anchorY}
          x2={line.petX}
          y2={line.petY}
        />
      )}
    </svg>
  );
}
