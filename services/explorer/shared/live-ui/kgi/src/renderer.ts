// Hosting adapter for the original KGI renderer, not an alternative renderer.
import * as PIXI from "pixi.js-legacy";
import { Ticker } from "@createjs/core";
import { Tween } from "@createjs/tweenjs";
import TimelineContainer from "./dag/TimelineContainer";
import { releaseBlockTextures } from "./dag/BlockSprite";
import { updateTheme } from "./dag/EdgeSprite";
import { disposeObject } from "./dag/dispose";
import { setTheme, theme } from "./dag/Theme";
import type { BlocksAndEdgesAndHeightGroups } from "./model/BlocksAndEdgesAndHeightGroups";

export type RendererFrame = {
    graph: BlocksAndEdgesAndHeightGroups;
    selected: string | null;
    offset: number;
    scale: number;
};

function applyQaspaTheme(dark: boolean) {
    setTheme(dark ? "dark" : "light");
    const palette = theme.components;
    palette.dag.backgroundColor = dark ? 0x0a1723 : 0xf1f8fa;
    // Neutral is deliberately not a blue/red consensus classification.
    palette.block.gray.color.main = dark ? 0x7de7ff : 0xc3e4eb;
    palette.block.gray.color.contrastText = 0x102033;
    palette.block.gray.color.highlight = dark ? 0xc9ff7d : 0x187b88;
    palette.block.gray.border.color = dark ? 0x254f63 : 0x8db7bf;
    palette.edge.normal.color = dark ? 0x608c9c : 0x587f8c;
    palette.height.color.contrastText = dark ? 0xa8c1cd : 0x475569;
    updateTheme();
}

/** One KGI scene per document. The source/controller belongs to the consumer. */
export class KgiRenderer {
    private app: PIXI.Application;
    private timeline: TimelineContainer;
    private frame: RendererFrame | null = null;
    private scale: number;
    private active = false;
    private disposed = false;
    private lastAnimating = false;
    private motionCount = 0;
    private lastVisibilityReport = 0;
    private dark: boolean;
    private reducedMotion: boolean;
    private readonly canvas: HTMLCanvasElement;

    constructor(canvas: HTMLCanvasElement, private readonly interactive: boolean, dark: boolean,
        private readonly select: (hash: string) => void, reducedMotion: boolean, private readonly clickable = false) {
        this.canvas = canvas;
        this.dark = dark;
        this.reducedMotion = reducedMotion;
        this.scale = interactive ? 0.4 : 0.95;
        applyQaspaTheme(dark);
        Ticker.timingMode = Ticker.RAF;
        Ticker.paused = true;
        this.app = new PIXI.Application({
            view: canvas, width: 1, height: 1, autoStart: false,
            autoDensity: true, resolution: Math.min(window.devicePixelRatio || 1, 2),
            // A transparent WebGL clear must also have zero RGB: the browser
            // composites a premultiplied canvas over the landing background.
            backgroundColor: interactive ? theme.components.dag.backgroundColor : 0x000000, backgroundAlpha: 0,
            antialias: true, sharedTicker: false,
        });
        // The non-interactive preview must not swallow a native touch scroll.
        if (!interactive) {
            // Preview has no selection/drag handlers. Keep it out of native
            // pointer hit testing so Pixi cannot intercept a page swipe.
            const interaction = this.app.renderer.plugins.interaction;
            if (interaction) interaction.autoPreventDefault = false;
            canvas.style.touchAction = "pan-y";
            if (!clickable) canvas.style.pointerEvents = "none";
        }
        canvas.addEventListener("pointermove", this.onPointerFeedback);
        canvas.addEventListener("pointerleave", this.onPointerFeedback);
        this.timeline = this.makeTimeline();
        canvas.dataset.engine = "kaspa-graph-inspector";
        canvas.dataset.animating = "false";
        canvas.dataset.motionCount = "0";
        canvas.dataset.theme = dark ? "dark" : "light";
        this.app.ticker.add(this.reportMotion);
    }

    private makeTimeline(): TimelineContainer {
        const timeline = new TimelineContainer(this.app, this.interactive || this.clickable, this.interactive);
        timeline.setScaleGetter(() => this.scale);
        if (this.interactive || this.clickable) {
            timeline.setBlockClickedListener(block => this.select(block.blockHash));
        }
        this.app.stage.addChild(timeline);
        return timeline;
    }

    private onPointerFeedback = () => {
        if (!this.active || !this.reducedMotion || this.disposed) return;
        // Pixi's pointer handlers run within the same native event. Settle
        // their tweens after dispatch, without restarting the animation loop.
        queueMicrotask(() => {
            if (this.active && this.reducedMotion && !this.disposed) this.settle();
        });
    };

    private reportMotion = () => {
        const animating = this.timeline.isAnimating();
        if (animating !== this.lastAnimating) {
            this.lastAnimating = animating;
            this.canvas.dataset.animating = String(animating);
            if (animating) this.canvas.dataset.motionCount = String(++this.motionCount);
        }
        // Diagnostics come from actual sprites and transforms. Publish only
        // while the original timeline moves, or at the final settled frame.
        if (animating || this.canvas.dataset.timelineX !== String(this.timeline.x)) {
            this.canvas.dataset.timelineX = String(this.timeline.x);
        }
        const now = performance.now();
        // Continuous arrivals can keep KGI moving indefinitely. Sample the
        // actual viewport during movement too, without a per-frame DOM write.
        if (!animating || now - this.lastVisibilityReport >= 100 || !this.canvas.dataset.visibleBlocks) {
            this.lastVisibilityReport = now;
            const visible = JSON.stringify(this.timeline.getVisibleBlockCenters());
            if (visible !== this.canvas.dataset.visibleBlocks) this.canvas.dataset.visibleBlocks = visible;
        }
    };

    private destroyTimeline() {
        Tween.removeAllTweens();
        delete this.canvas.dataset.visibleBlocks;
        delete this.canvas.dataset.renderedGraph;
        this.app.stage.removeChild(this.timeline);
        disposeObject(this.timeline);
        releaseBlockTextures(this.app);
    }

    resize(width: number, height: number) {
        if (this.disposed || width < 1 || height < 1) return;
        const w = Math.max(1, Math.round(width)), h = Math.max(1, Math.round(height));
        if (w === this.app.screen.width && h === this.app.screen.height) return;
        this.destroyTimeline();
        this.app.renderer.resize(w, h);
        this.timeline = this.makeTimeline();
        this.apply();
    }

    setTheme(dark: boolean) {
        if (this.disposed || dark === this.dark) return;
        this.dark = dark;
        applyQaspaTheme(dark);
        this.app.renderer.backgroundColor = this.interactive ? theme.components.dag.backgroundColor : 0x000000;
        this.canvas.dataset.theme = dark ? "dark" : "light";
        this.restore();
    }

    // Pixi restores its context; KGI's generated textures need a fresh scene.
    restore() {
        if (this.disposed) return;
        this.destroyTimeline();
        this.timeline = this.makeTimeline();
        this.apply();
    }

    // KGI is the only CreateJS consumer in this document. Pausing advances
    // no tweens but still schedules RAF; reset actually stops that driver.
    private stopAnimationDriver() {
        this.app.stop();
        Ticker.paused = true;
        Ticker.reset();
    }

    private startAnimationDriver() {
        Ticker.timingMode = Ticker.RAF;
        // TweenJS beta.4 registers only once internally. Restore its public
        // tick listener explicitly after reset, without touching private flags.
        Ticker.addEventListener("tick", Tween);
        Ticker.paused = false;
        this.app.start();
    }

    setActive(active: boolean) {
        if (this.disposed || active === this.active) return;
        this.active = active;
        if (!active) this.stopAnimationDriver();
        else {
            this.apply();
            if (!this.reducedMotion) this.startAnimationDriver();
        }
    }

    setReducedMotion(reduced: boolean) {
        if (this.disposed || reduced === this.reducedMotion) return;
        this.reducedMotion = reduced;
        if (reduced) {
            this.stopAnimationDriver();
            this.settle();
        } else if (this.active) this.startAnimationDriver();
    }

    update(frame: RendererFrame) {
        this.frame = frame;
        this.apply();
    }

    private settle() {
        if (this.reducedMotion) {
            Tween.tick(1000, false);
            // The first Tween.get can initialize the global ticker even when
            // reduced motion was enabled before mounting.
            Ticker.reset();
        }
        this.reportMotion();
        if (this.active && this.reducedMotion) this.app.render();
    }

    private apply() {
        if (this.disposed || !this.frame || this.app.screen.width <= 1 || this.app.screen.height <= 1) return;
        // Keep the last frame while the preview is off screen. No per-block
        // allocation or drawing is necessary until it is visible again.
        if (!this.active) return;
        const {graph, selected, offset, scale:requestedScale} = this.frame;
        if (graph.blocks.length === 0) return;
        const dense = Math.max(1,...graph.heightGroups.map(group=>group.size));
        const scale = Math.min(requestedScale, theme.components.timeline.maxBlocksPerHeight / dense * .9);
        const scaleChanged = this.scale !== scale;
        this.scale = scale;
        const first = graph.heightGroups[0].height;
        const last = graph.heightGroups[graph.heightGroups.length - 1].height;
        const rightMargin = Math.min(theme.components.dag.headMinRightMargin, this.app.screen.width / 5);
        const slots = this.timeline.getVisibleSlotAmountAfterHalfTheScreen(rightMargin);
        const selectedBlock = graph.blocks.find(block => block.blockHash === selected) ?? null;
        const target = Math.max(first, Math.min(last, (selectedBlock?.height ?? last - slots) + offset));
        if (scaleChanged || target !== this.timeline.getTargetHeight()) this.timeline.setTargetHeight(target, graph);
        this.timeline.setBlocksAndEdgesAndHeightGroups(graph, selectedBlock);
        this.timeline.setTargetBlock(selectedBlock);
        if (scaleChanged) this.timeline.recalculatePositions();
        this.canvas.dataset.renderedGraph = JSON.stringify(this.timeline.getRenderedGraph());
        this.canvas.dataset.scale = String(this.scale);
        this.settle();
    }

    destroy() {
        if (this.disposed) return;
        this.disposed = true;
        this.stopAnimationDriver();
        this.canvas.removeEventListener("pointermove", this.onPointerFeedback);
        this.canvas.removeEventListener("pointerleave", this.onPointerFeedback);
        this.app.ticker.remove(this.reportMotion);
        this.destroyTimeline();
        this.app.destroy(false, { children: true });
        delete this.canvas.dataset.renderedGraph;
        delete this.canvas.dataset.timelineX;
        delete this.canvas.dataset.animating;
    }
}
