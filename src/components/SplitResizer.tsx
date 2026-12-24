import React, { useEffect, useRef } from "react";

interface SplitResizerProps {
  orientation?: "vertical" | "horizontal";
  onResize: (delta: number) => void;
}

export const SplitResizer: React.FC<SplitResizerProps> = ({
  orientation = "vertical",
  onResize,
}) => {
  const draggingRef = useRef(false);
  const lastPosRef = useRef(0);

  useEffect(() => {
    const onMove = (e: PointerEvent) => {
      if (!draggingRef.current) return;
      const current = orientation === "vertical" ? e.clientX : e.clientY;
      const delta = current - lastPosRef.current;
      lastPosRef.current = current;
      onResize(delta);
    };

    const onUp = () => {
      draggingRef.current = false;
      document.body.style.cursor = "";
    };

    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    return () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
  }, [orientation, onResize]);

  if (orientation === "horizontal") {
    return (
      <div
        onPointerDown={(e) => {
          draggingRef.current = true;
          lastPosRef.current = e.clientY;
          document.body.style.cursor = "row-resize";
        }}
        className="relative shrink-0 cursor-row-resize group"
        style={{ height: 5, marginTop: -2, marginBottom: -3, zIndex: 10 }}
      >
        <div
          className="h-[1px] w-full my-auto transition-colors group-hover:bg-[var(--accent)]"
          style={{ backgroundColor: "var(--border-subtle)" }}
        />
      </div>
    );
  }

  return (
    <div
      onPointerDown={(e) => {
        draggingRef.current = true;
        lastPosRef.current = e.clientX;
        document.body.style.cursor = "col-resize";
      }}
      className="relative shrink-0 cursor-col-resize group"
      style={{ width: 5, marginLeft: -2, marginRight: -3, zIndex: 10 }}
    >
      <div
        className="w-[1px] h-full mx-auto transition-colors group-hover:bg-[var(--accent)]"
        style={{ backgroundColor: "var(--border-subtle)" }}
      />
    </div>
  );
};
