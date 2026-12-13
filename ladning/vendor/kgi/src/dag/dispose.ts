import * as PIXI from "pixi.js-legacy";
import { Tween } from "@createjs/tweenjs";

// Renderer-owned objects only. Text owns its texture; sprites borrow the
// renderer's shared textures, released by the host after destroying the scene.
export function disposeObject(object: PIXI.DisplayObject): void {
    Tween.removeTweens(object);
    Tween.removeTweens(object.scale);
    Tween.removeTweens(object.position);
    if (object instanceof PIXI.Container) {
        for (const child of object.removeChildren()) disposeObject(child);
    }
    if (object instanceof PIXI.Text) object.destroy({ children: false, texture: true, baseTexture: true });
    else if (object instanceof PIXI.Container) object.destroy({ children: false });
    else object.destroy();
}
export function disposeChildren(container: PIXI.Container): void {
    for (const child of container.removeChildren()) disposeObject(child);
}
export function disposeChild(container: PIXI.Container, child: PIXI.DisplayObject): void {
    if (child.parent !== container) return;
    container.removeChild(child);
    disposeObject(child);
}
