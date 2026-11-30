const POINT_BYTES = 16;
const BATCH_POINTS = 8_000_000;
const UPLOAD_BYTES = 8 * 1024 * 1024;
const PICK_RADIUS = 4;
const PICK_ROW_BYTES = 256;

export async function createRenderer(canvas, onStatus, onError) {
    if (!navigator.gpu) {
        throw new Error("WebGPU is unavailable. Open this page in a WebGPU-enabled browser over HTTPS or localhost.");
    }
    const adapter = await navigator.gpu.requestAdapter({ powerPreference: "high-performance" });
    if (!adapter) throw new Error("No WebGPU adapter was found.");
    const device = await adapter.requestDevice();
    device.lost.then(({ message }) => onError(new Error(message || "The WebGPU device was lost.")));
    device.addEventListener("uncapturederror", ({ error }) => onError(error));

    onStatus("Loading viewer…");
    const [wasm, shaderSource] = await Promise.all([
        fetchAsset("./pc_web.wasm", (response) => response.arrayBuffer())
            .then((bytes) => WebAssembly.instantiate(bytes)),
        fetchAsset("./shader.wgsl", (response) => response.text()),
    ]);
    const scene = wasm.instance.exports;
    const context = canvas.getContext("webgpu");
    if (!context) throw new Error("Could not create a WebGPU canvas.");
    const format = navigator.gpu.getPreferredCanvasFormat();
    context.configure({ device, format, alphaMode: "opaque" });

    onStatus("Generating point cloud…");
    await nextFrame();
    const count = scene.point_count();
    const points = new Uint8Array(scene.memory.buffer, scene.point_data(), count * POINT_BYTES);
    const shader = device.createShaderModule({ code: shaderSource });
    const cameraBuffer = device.createBuffer({
        size: 80,
        usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
    });
    const cameraLayout = device.createBindGroupLayout({
        entries: [{ binding: 0, visibility: GPUShaderStage.VERTEX, buffer: { type: "uniform" } }],
    });
    const cameraGroup = device.createBindGroup({
        layout: cameraLayout,
        entries: [{ binding: 0, resource: { buffer: cameraBuffer } }],
    });
    const layout = device.createPipelineLayout({ bindGroupLayouts: [cameraLayout] });
    const picks = device.createBuffer({
        size: PICK_ROW_BYTES * (PICK_RADIUS * 2 + 1),
        usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ,
    });

    const batches = [];
    for (let start = 0; start < count; start += BATCH_POINTS) {
        onStatus(`Uploading ${start.toLocaleString()} of ${count.toLocaleString()} points…`);
        await nextFrame();
        const length = Math.min(BATCH_POINTS, count - start);
        const size = length * POINT_BYTES;
        const vertices = device.createBuffer({
            size,
            usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST,
        });
        const flags = device.createBuffer({
            size: length * 4,
            usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST,
        });
        for (let offset = 0; offset < size; offset += UPLOAD_BYTES) {
            device.queue.writeBuffer(vertices, offset, points, start * POINT_BYTES + offset,
                Math.min(UPLOAD_BYTES, size - offset));
        }
        const pipeline = await device.createRenderPipelineAsync({
            layout,
            vertex: {
                module: shader,
                entryPoint: "vs",
                constants: { point_offset: start },
                buffers: [
                    {
                        arrayStride: POINT_BYTES,
                        stepMode: "instance",
                        attributes: [
                            { shaderLocation: 0, offset: 0, format: "float32x3" },
                            { shaderLocation: 1, offset: 12, format: "unorm8x4" },
                        ],
                    },
                    {
                        arrayStride: 4,
                        stepMode: "instance",
                        attributes: [{ shaderLocation: 2, offset: 0, format: "uint32" }],
                    },
                ],
            },
            fragment: { module: shader, entryPoint: "fs", targets: [{ format }, { format: "r32uint" }] },
            primitive: { topology: "triangle-strip" },
            depthStencil: { format: "depth32float", depthWriteEnabled: true, depthCompare: "less" },
        });
        await device.queue.onSubmittedWorkDone();
        batches.push({ length, vertices, flags, pipeline });
    }

    let ids;
    let depth;
    const selectionFlag = new Uint32Array(1);
    return {
        scene,
        count,
        draw(minPixels, diameter) {
            const { clientWidth, clientHeight } = canvas;
            const limit = device.limits.maxTextureDimension2D;
            const scale = Math.min(window.devicePixelRatio, 2, limit / Math.max(1, clientWidth, clientHeight));
            const width = Math.max(1, Math.round(clientWidth * scale));
            const height = Math.max(1, Math.round(clientHeight * scale));
            if (!ids || width !== canvas.width || height !== canvas.height) {
                canvas.width = width;
                canvas.height = height;
                ids?.destroy();
                depth?.destroy();
                ids = device.createTexture({
                    size: [width, height],
                    format: "r32uint",
                    usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_SRC,
                });
                depth = device.createTexture({
                    size: [width, height],
                    format: "depth32float",
                    usage: GPUTextureUsage.RENDER_ATTACHMENT,
                });
            }
            const uniform = scene.camera_uniform(width, height, minPixels, diameter);
            device.queue.writeBuffer(cameraBuffer, 0, new Float32Array(scene.memory.buffer, uniform, 20));
            const encoder = device.createCommandEncoder();
            const pass = encoder.beginRenderPass({
                colorAttachments: [
                    {
                        view: context.getCurrentTexture().createView(),
                        clearValue: { r: 0.035, g: 0.047, b: 0.067, a: 1 },
                        loadOp: "clear",
                        storeOp: "store",
                    },
                    { view: ids.createView(), loadOp: "clear", storeOp: "store" },
                ],
                depthStencilAttachment: {
                    view: depth.createView(),
                    depthClearValue: 1,
                    depthLoadOp: "clear",
                    depthStoreOp: "discard",
                },
            });
            for (const { pipeline, vertices, flags, length } of batches) {
                pass.setPipeline(pipeline);
                pass.setBindGroup(0, cameraGroup);
                pass.setVertexBuffer(0, vertices);
                pass.setVertexBuffer(1, flags);
                pass.draw(4, length);
            }
            pass.end();
            device.queue.submit([encoder.finish()]);
            return device.queue.onSubmittedWorkDone();
        },
        async pick(clientX, clientY) {
            const rect = canvas.getBoundingClientRect();
            const x = Math.floor((clientX - rect.left) * canvas.width / rect.width);
            const y = Math.floor((clientY - rect.top) * canvas.height / rect.height);
            if (!ids || x < 0 || y < 0 || x >= canvas.width || y >= canvas.height) return 0;
            const left = Math.max(0, x - PICK_RADIUS);
            const top = Math.max(0, y - PICK_RADIUS);
            const width = Math.min(canvas.width, x + PICK_RADIUS + 1) - left;
            const height = Math.min(canvas.height, y + PICK_RADIUS + 1) - top;
            const encoder = device.createCommandEncoder();
            encoder.copyTextureToBuffer(
                { texture: ids, origin: [left, top] },
                { buffer: picks, bytesPerRow: PICK_ROW_BYTES },
                [width, height],
            );
            device.queue.submit([encoder.finish()]);
            await picks.mapAsync(GPUMapMode.READ);
            try {
                const pixels = new Uint32Array(picks.getMappedRange());
                let closest = 0;
                let distance = Infinity;
                for (let row = 0; row < height; row++) {
                    for (let column = 0; column < width; column++) {
                        const id = pixels[row * (PICK_ROW_BYTES / 4) + column];
                        const radius = Math.max(Math.abs(left + column - x), Math.abs(top + row - y));
                        if (id && radius < distance) {
                            closest = id;
                            distance = radius;
                        }
                    }
                }
                return closest;
            } finally {
                picks.unmap();
            }
        },
        describe(encodedId) {
            const id = encodedId - 1;
            const xyz = new Float32Array(scene.memory.buffer, scene.point_data() + id * POINT_BYTES, 3);
            return `#${id} · X ${xyz[0].toFixed(1)} · Y ${xyz[1].toFixed(1)} · Z ${xyz[2].toFixed(1)} mm`;
        },
        select(id, additive) {
            const changes = scene.select_point(id, Number(additive));
            for (let index = 0; index < changes; index++) {
                const change = scene.selection_change(index);
                const point = change >>> 1;
                selectionFlag[0] = change & 1;
                const batch = batches[Math.floor(point / BATCH_POINTS)];
                device.queue.writeBuffer(batch.flags, (point % BATCH_POINTS) * 4, selectionFlag);
            }
            return scene.selected_count();
        },
    };
}

async function fetchAsset(path, read) {
    const response = await fetch(new URL(path, import.meta.url));
    if (!response.ok) throw new Error(`Could not load ${path} (${response.status}).`);
    return read(response);
}

function nextFrame() {
    return new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve, 0)));
}
