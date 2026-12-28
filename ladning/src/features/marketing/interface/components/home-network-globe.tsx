"use client";

import { useEffect, useRef, useState } from "react";
import { demoGlobeFeed, type GlobeEvent, type GlobeSite } from "./home-globe-feed";
import { land } from "./home-globe-land";
import "./home-network-globe.css";

type Vector = readonly [number, number, number];

function direction(site: Pick<GlobeSite, "latitude" | "longitude">): Vector {
  const lat = site.latitude * Math.PI / 180;
  const lon = site.longitude * Math.PI / 180;
  return [Math.cos(lat) * Math.sin(lon), Math.sin(lat), Math.cos(lat) * Math.cos(lon)];
}

const regions = [
  { name: "North America", latitude: 44, longitude: -103 },
  { name: "South America", latitude: -12, longitude: -60 },
  { name: "Europe", latitude: 50, longitude: 22 },
  { name: "Africa", latitude: 5, longitude: 19 },
  { name: "Asia", latitude: 40, longitude: 88 },
  { name: "Oceania", latitude: -26, longitude: 139 },
].map((region) => ({ name: region.name, position: direction(region) }));

const feed = demoGlobeFeed;
const arrowMovement = new Map([
  ["ArrowLeft", [-1, 0]], ["ArrowRight", [1, 0]],
  ["ArrowUp", [0, -1]], ["ArrowDown", [0, 1]],
]);

export function HomeNetworkGlobe() {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [ready, setReady] = useState(false);
  const [totals, setTotals] = useState<{ nodes: number; miners: number }>();

  useEffect(() => {
    const element = canvas.current;
    const ctx = element?.getContext("2d");
    if (!element || !ctx) return;

    const surface = element;
    const motion = window.matchMedia("(prefers-reduced-motion: reduce)");
    let sites = new Map<string, GlobeSite & { position: Vector }>();
    let events: (GlobeEvent & { start: number })[] = [];
    let phi = 0;
    let tilt = .28;
    let paused = false;
    let drag: { id: number; x: number; y: number } | undefined;
    let last = 0;
    let elapsed = 0;
    let width = 0;
    let height = 0;
    let ratio = 1;
    let animation = 0;
    let visible = true;

    function draw(time: number) {
      if (!ctx || !width || !height) return;
      const moving = !paused && !motion.matches;
      const delta = last ? Math.max(0, Math.min(56, time - last)) : 0;
      last = time;
      if (moving) elapsed += delta;
      if (moving && !drag) phi += delta / 16000;
      const cosTilt = Math.cos(tilt), sinTilt = Math.sin(tilt);
      const cosPhi = Math.cos(phi), sinPhi = Math.sin(phi);
      const cx = width / 2, cy = height / 2;
      const radius = width * 0.335;
      const project = ([x, y, z]: Vector, scale = 1) => {
        const along = -sinPhi * x + cosPhi * z;
        const sx = cosPhi * x + sinPhi * z;
        const sy = cosTilt * y - sinTilt * along;
        const depth = sinTilt * y + cosTilt * along;
        return {
          x: cx + radius * sx * scale,
          y: cy - radius * sy * scale,
          depth: depth * scale,
          visible: depth >= 0 || Math.hypot(sx, sy) * scale >= 1,
        };
      };

      ctx.clearRect(0, 0, width, height);
      const ocean = ctx.createRadialGradient(cx - radius * .3, cy - radius * .36, 0, cx, cy, radius);
      ocean.addColorStop(0, "#193d33");
      ocean.addColorStop(1, "#081613");
      ctx.beginPath();
      ctx.arc(cx, cy, radius, 0, 2 * Math.PI);
      ctx.fillStyle = ocean;
      ctx.fill();
      ctx.strokeStyle = "#4d8f78";
      ctx.lineWidth = 1;
      ctx.stroke();

      ctx.fillStyle = "#8fd5b4";
      for (const dot of land) {
        const p = project(dot);
        if (p.depth <= 0) continue;
        ctx.globalAlpha = .25 + .65 * p.depth;
        const size = .9 + 1.3 * p.depth;
        ctx.fillRect(p.x - size / 2, p.y - size / 2, size, size);
      }
      ctx.globalAlpha = 1;

      events = events.filter((event) => elapsed - event.start < 2800);
      for (const event of events) {
        const from = sites.get(event.from)?.position;
        const to = sites.get(event.to)?.position;
        if (!from || !to) continue;
        const block = event.kind === "block";
        const age = elapsed - event.start;
        const flight = block ? 2100 : 1600;
        const fade = 650;
        if (age < 0 || age >= flight + fade) continue;
        const progress = Math.min(1, age / flight);
        const arcPoint = (t: number) => {
          const x = from[0] * (1 - t) + to[0] * t;
          const y = from[1] * (1 - t) + to[1] * t;
          const z = from[2] * (1 - t) + to[2] * t;
          const length = Math.hypot(x, y, z);
          return length > 1e-6 ? project([x / length, y / length, z / length],
            1 + Math.sin(Math.PI * t) * (block ? .31 : .14)) : null;
        };
        const color = block ? "#cdff8b" : "#8ee9ff";
        ctx.strokeStyle = color;
        ctx.lineWidth = block ? 2 : 1;
        const opacity = 1 - Math.max(0, age - flight) / fade;
        ctx.globalAlpha = .28 * opacity;
        ctx.setLineDash(block ? [] : [2, 4]);
        ctx.beginPath();
        let previousVisible = false;
        for (let step = 0; step <= 32; step++) {
          const p = arcPoint(step / 32);
          if (p?.visible) {
            if (previousVisible) ctx.lineTo(p.x, p.y);
            else ctx.moveTo(p.x, p.y);
          }
          previousVisible = p?.visible ?? false;
        }
        ctx.stroke();
        ctx.setLineDash([]);
        ctx.globalAlpha = opacity;
        const pulse = arcPoint(progress);
        if (!pulse?.visible) continue;
        ctx.fillStyle = color;
        ctx.shadowColor = color;
        ctx.shadowBlur = 9;
        if (block) {
          ctx.save();
          ctx.translate(pulse.x, pulse.y);
          ctx.rotate(Math.PI / 4);
          ctx.fillRect(-3, -3, 6, 6);
          ctx.restore();
        } else {
          ctx.beginPath();
          ctx.arc(pulse.x, pulse.y, 2.2, 0, Math.PI * 2);
          ctx.fill();
        }
        ctx.shadowBlur = 0;
      }

      ctx.globalAlpha = 1;
      const labels = regions.map(({ name, position }) => ({ name, ...project(position) }))
        .filter(({ depth }) => depth > .3)
        .sort((left, right) => right.depth - left.depth);
      const occupied: { x: number; y: number; halfWidth: number }[] = [];
      const fontSize = Math.max(10, Math.min(13, width * .023));
      ctx.font = `600 ${fontSize}px system-ui, sans-serif`;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.lineJoin = "round";
      ctx.lineWidth = 3;
      ctx.strokeStyle = "#10241e";
      ctx.fillStyle = "#e3f6ed";
      for (const { name, x, y, depth } of labels) {
        const halfWidth = ctx.measureText(name).width / 2;
        if (occupied.some((label) => Math.abs(y - label.y) < fontSize * 1.4
          && Math.abs(x - label.x) < halfWidth + label.halfWidth + 8)) continue;
        occupied.push({ x, y, halfWidth });
        ctx.globalAlpha = Math.min(.9, (depth - .3) * 2);
        ctx.strokeText(name, x, y);
        ctx.fillText(name, x, y);
      }
      ctx.lineJoin = "miter";
      ctx.globalAlpha = 1;

      const towers = Array.from(sites.values(), (site, index) => ({
        site,
        index,
        base: project(site.position),
        tip: project(site.position, 1 + .12 + .13 * Math.log1p(site.count)),
      })).sort((left, right) => left.tip.depth - right.tip.depth);

      // Clip the entire rear silhouette, including rounded ends and glow.
      const outsidePlanet = new Path2D();
      outsidePlanet.rect(0, 0, width, height);
      outsidePlanet.moveTo(cx + radius, cy);
      outsidePlanet.arc(cx, cy, radius, 0, 2 * Math.PI);

      for (const { site, index, base, tip } of towers) {
        const dx = tip.x - base.x, dy = tip.y - base.y;
        const length = Math.hypot(dx, dy);
        const thickness = Math.max(5, width * .015);
        const half = thickness / 2;
        const miner = site.kind === "miner";
        const surface = miner ? "#96c94b" : "#5fbacb";
        const highlight = miner ? "#e5ffa9" : "#caf8ff";
        const shade = miner ? "#304b22" : "#234656";
        const glow = moving ? .87 + .12 * Math.sin(elapsed / 1100 + index * 1.9) : 1;

        ctx.save();
        if (base.depth < 0) ctx.clip(outsidePlanet, "evenodd");
        ctx.translate(base.x, base.y);
        ctx.rotate(Math.atan2(dy, dx));

        // The projected capsule keeps the tower's diameter even end-on.
        const silhouette = new Path2D();
        silhouette.roundRect(-half, -half, length + thickness, thickness, half);
        const body = ctx.createLinearGradient(0, -half, 0, half);
        body.addColorStop(0, shade);
        body.addColorStop(.27, surface);
        body.addColorStop(.43, highlight);
        body.addColorStop(.65, surface);
        body.addColorStop(1, shade);
        ctx.globalAlpha = glow;
        ctx.fillStyle = body;
        ctx.shadowColor = surface;
        ctx.shadowBlur = 6;
        ctx.fill(silhouette);
        ctx.shadowBlur = 0;

        // Blend in rounded frontal lighting continuously as the axis
        // aligns with the viewing direction.
        const capLight = Math.max(0, base.depth) ** 5;
        if (capLight > 0) {
          const light = ctx.createRadialGradient(length, 0, 0, length, 0, half + length * .5);
          light.addColorStop(0, highlight);
          light.addColorStop(.52, surface);
          light.addColorStop(1, shade);
          ctx.globalAlpha = glow * capLight;
          ctx.fillStyle = light;
          ctx.fill(silhouette);
        }
        ctx.restore();
      }
      ctx.globalAlpha = 1;
    }

    function tick(time: number) {
      animation = 0;
      draw(time);
      schedule();
    }

    function schedule() {
      if (!animation && visible && !document.hidden && !motion.matches && !paused) {
        animation = requestAnimationFrame(tick);
      }
    }

    function updatePlayback() {
      cancelAnimationFrame(animation);
      animation = 0;
      last = 0;
      draw(performance.now());
      schedule();
    }

    function rotate(horizontal: number, vertical: number) {
      phi += horizontal;
      tilt = Math.max(-1.25, Math.min(1.25, tilt + vertical));
      draw(performance.now());
    }

    function pointerDown(event: PointerEvent) {
      if (drag || !event.isPrimary || event.button !== 0) return;
      drag = { id: event.pointerId, x: event.clientX, y: event.clientY };
      surface.setPointerCapture(event.pointerId);
    }

    function pointerMove(event: PointerEvent) {
      if (!drag || drag.id !== event.pointerId) return;
      rotate((event.clientX - drag.x) * .008, (event.clientY - drag.y) * .008);
      drag = { id: event.pointerId, x: event.clientX, y: event.clientY };
    }

    function endDrag(event: PointerEvent) {
      if (drag?.id === event.pointerId) drag = undefined;
    }

    function keyDown(event: KeyboardEvent) {
      const direction = arrowMovement.get(event.key);
      if (direction) {
        event.preventDefault();
        rotate(direction[0] * .2, direction[1] * .2);
      } else if (event.key === " " && !event.repeat) {
        event.preventDefault();
        paused = !paused;
        updatePlayback();
      }
    }

    const resize = new ResizeObserver(() => {
      width = element.clientWidth;
      height = element.clientHeight;
      if (!width || !height) return;
      ratio = Math.min(devicePixelRatio || 1, 2);
      element.width = Math.round(width * ratio);
      element.height = Math.round(height * ratio);
      ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
      draw(performance.now());
      setReady(true);
      schedule();
    });
    const intersection = new IntersectionObserver(([entry]) => {
      visible = entry.isIntersecting;
      updatePlayback();
    });
    const unsubscribe = feed.subscribe((snapshot, counts) => {
      sites = new Map(snapshot.map((site) => [site.id, { ...site, position: direction(site) }]));
      setTotals(counts);
      draw(performance.now());
    }, (event) => {
      if (visible && !document.hidden && !paused && !motion.matches) {
        events.push({ ...event, start: elapsed });
        if (events.length > 24) events.shift();
      }
    });
    resize.observe(element);
    intersection.observe(element);
    motion.addEventListener("change", updatePlayback);
    document.addEventListener("visibilitychange", updatePlayback);
    const controls = new AbortController();
    const options = { signal: controls.signal };
    element.addEventListener("pointerdown", pointerDown, options);
    element.addEventListener("pointermove", pointerMove, options);
    element.addEventListener("pointerup", endDrag, options);
    element.addEventListener("pointercancel", endDrag, options);
    element.addEventListener("lostpointercapture", endDrag, options);
    element.addEventListener("keydown", keyDown, options);
    return () => {
      unsubscribe();
      resize.disconnect();
      intersection.disconnect();
      motion.removeEventListener("change", updatePlayback);
      document.removeEventListener("visibilitychange", updatePlayback);
      controls.abort();
      cancelAnimationFrame(animation);
    };
  }, []);

  return (
    <figure className="rr-network-globe" aria-label="Qaspa network activity">
      <div className="rr-network-globe__stage" data-ready={ready}>
        <canvas ref={canvas} tabIndex={ready ? 0 : undefined}
          aria-label={`${feed.label}. Drag or use arrow keys to rotate. Space toggles automatic motion.`} />
      </div>
      <figcaption className="rr-network-globe__caption">
        <dl>
          <div><dt>Nodes</dt><dd>{totals?.nodes ?? "—"}</dd></div>
          <div><dt>Mining workers</dt><dd>{totals?.miners ?? "—"}</dd></div>
        </dl>
        <ul><li>Blocks</li><li>Transactions</li></ul>
      </figcaption>
    </figure>
  );
}
