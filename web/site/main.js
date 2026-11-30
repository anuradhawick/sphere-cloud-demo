import { createRenderer } from "./renderer.js";

const canvas = document.querySelector("#cloud");
const status = document.querySelector("#scene-status");
const controls = document.querySelector("#controls");
const error = document.querySelector("#error");
const diameter = document.querySelector("#point-size");
const minimum = document.querySelector("#min-size");
const selected = document.querySelector("#selected");
const pointInfo = document.querySelector("#point-info");
const actions = document.querySelector("#point-actions");
const selectButton = document.querySelector("#select-point");
const toggleButton = document.querySelector("#toggle-point");

let failed = false;

function showError(problem) {
    if (failed) return;
    failed = true;
    status.textContent = "Viewer unavailable";
    error.textContent = problem.message || String(problem);
    error.hidden = false;
    controls.disabled = true;
}

try {
    const renderer = await createRenderer(canvas, (message) => { status.textContent = message; }, showError);
    if (!failed) start(renderer);
} catch (problem) {
    showError(problem);
}

function start(renderer) {
    let dirty = true;
    let firstFrame = true;
    let scheduled = false;
    let pointer;
    let hover;
    let hoverVersion = 0;
    let actionId = 0;
    const clicks = [];

    function refresh() {
        dirty = true;
        hideHover();
        schedule();
    }

    function applySelection(id, additive) {
        selected.textContent = `${renderer.select(id, additive).toLocaleString()} selected`;
        actions.hidden = true;
        refresh();
    }

    function schedule() {
        if (scheduled || failed) return;
        scheduled = true;
        requestAnimationFrame(async () => {
            try {
                if (dirty) {
                    dirty = false;
                    await renderer.draw(Number(minimum.value), Number(diameter.value));
                    if (firstFrame && !failed) {
                        firstFrame = false;
                        status.textContent = `${renderer.count.toLocaleString()} points · WebGPU`;
                        controls.disabled = false;
                    }
                }
                if (!dirty && clicks.length) {
                    const click = clicks.shift();
                    const id = await renderer.pick(click.x, click.y);
                    if (click.menu) {
                        actionId = id;
                        document.querySelector("#action-point").textContent = id
                            ? renderer.describe(id)
                            : "No point under cursor";
                        selectButton.disabled = !id;
                        toggleButton.disabled = !id;
                        actions.hidden = false;
                    } else {
                        applySelection(id, click.additive);
                    }
                } else if (!dirty && hover) {
                    const { x, y, version } = hover;
                    hover = undefined;
                    const id = await renderer.pick(x, y);
                    if (version === hoverVersion) {
                        pointInfo.textContent = id ? renderer.describe(id) : "";
                        pointInfo.hidden = !id;
                    }
                }
            } catch (problem) {
                showError(problem);
            } finally {
                scheduled = false;
                if (dirty || clicks.length || hover) schedule();
            }
        });
    }

    function hideHover() {
        hover = undefined;
        hoverVersion++;
        pointInfo.hidden = true;
    }

    new ResizeObserver(refresh).observe(canvas);
    window.addEventListener("resize", refresh);
    for (const [input, output, unit] of [
        [diameter, "#diameter-value", "mm"],
        [minimum, "#minimum-value", "px"],
    ]) {
        input.addEventListener("input", () => {
            document.querySelector(output).value = `${Number(input.value)} ${unit}`;
            refresh();
        });
    }
    document.querySelector("#reset").addEventListener("click", () => {
        renderer.scene.reset_view();
        actions.hidden = true;
        refresh();
    });
    document.querySelector("#clear").addEventListener("click", () => applySelection(0, false));
    selectButton.addEventListener("click", () => applySelection(actionId, false));
    toggleButton.addEventListener("click", () => applySelection(actionId, true));

    canvas.addEventListener("contextmenu", (event) => event.preventDefault());
    canvas.addEventListener("pointerdown", (event) => {
        if (pointer || (event.button !== 0 && event.button !== 2)) return;
        const { pointerId, clientX: x, clientY: y, button } = event;
        pointer = { pointerId, x, y, startX: x, startY: y, button, dragged: false };
        canvas.setPointerCapture(pointerId);
        hideHover();
        actions.hidden = true;
    });
    canvas.addEventListener("pointermove", (event) => {
        const { clientX: x, clientY: y, pointerId } = event;
        if (!pointer) {
            hover = { x, y, version: ++hoverVersion };
            schedule();
            return;
        }
        if (pointer.pointerId !== pointerId) return;
        pointer.dragged ||= Math.hypot(x - pointer.startX, y - pointer.startY) > 4;
        if (!pointer.dragged) return;
        const dx = x - pointer.x;
        const dy = y - pointer.y;
        if (pointer.button === 2) renderer.scene.pan(dx, dy, canvas.clientHeight);
        else renderer.scene.orbit(dx, dy);
        pointer.x = x;
        pointer.y = y;
        refresh();
    });
    canvas.addEventListener("pointerup", (event) => {
        if (pointer?.pointerId !== event.pointerId) return;
        if (!pointer.dragged) {
            clicks.push({
                x: event.clientX,
                y: event.clientY,
                menu: pointer.button === 2,
                additive: event.ctrlKey || event.metaKey,
            });
            schedule();
        }
        pointer = undefined;
    });
    canvas.addEventListener("lostpointercapture", (event) => {
        if (pointer?.pointerId === event.pointerId) pointer = undefined;
    });
    canvas.addEventListener("pointerleave", hideHover);
    canvas.addEventListener("wheel", (event) => {
        event.preventDefault();
        const unit = [1, 16, canvas.clientHeight][event.deltaMode] ?? 1;
        renderer.scene.zoom(-event.deltaY * unit);
        refresh();
    }, { passive: false });
    canvas.addEventListener("keydown", (event) => {
        switch (event.key) {
            case "ArrowLeft": renderer.scene.orbit(-12, 0); break;
            case "ArrowRight": renderer.scene.orbit(12, 0); break;
            case "ArrowUp": renderer.scene.orbit(0, -12); break;
            case "ArrowDown": renderer.scene.orbit(0, 12); break;
            case "+": case "=": renderer.scene.zoom(100); break;
            case "-": renderer.scene.zoom(-100); break;
            case "Escape": applySelection(0, false); break;
            default: return;
        }
        event.preventDefault();
        refresh();
    });

    status.textContent = "Rendering first frame…";
    schedule();
}
