"use client";
import { useEffect, useState, type RefObject } from "react";

// Invalidated WebGL objects must not be reused after a browser context loss.
// Changing this generation tears down the old renderer and initializes a new
// one only once the same canvas has a restored context.
export function useWebGLRevision(canvasRef: RefObject<HTMLCanvasElement | null>): number {
  const [revision, setRevision] = useState(0);
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const lost = (event: Event) => { event.preventDefault(); setRevision(n => n + 1); };
    const restored = () => setRevision(n => n + 1);
    canvas.addEventListener("webglcontextlost", lost);
    canvas.addEventListener("webglcontextrestored", restored);
    return () => {
      canvas.removeEventListener("webglcontextlost", lost);
      canvas.removeEventListener("webglcontextrestored", restored);
    };
  }, [canvasRef]);
  return revision;
}
