// Qt owns all rendering here: instanced quad geometry and built-in materials.
// This adapter only supplies geometry buffers and observes presented frames.
#include <QImage>
#include <QPointer>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuick3DGeometry>
#include <QQuick3DInstancing>
#include <QQuick3DTextureData>
#include <QQuickWindow>
#include <QVector3D>

#include <algorithm>
#include <cmath>
#include <cstdint>

struct Point {
    float xyz[3];
    std::uint8_t color[4];
};

static_assert(sizeof(Point) == 16);

// One Qt instance table, not one QObject per point. The mesh is shared by all
// instances. Qt keeps this table on the GPU; orbiting never rebuilds it.
class Instances final : public QQuick3DInstancing {
    QByteArray data;
    int count = 0;

  protected:
    QByteArray getInstanceBuffer(int* instanceCount) override {
        *instanceCount = count;
        return data;
    }

  public:
    void upload(const Point* points, std::uint32_t size, bool colors) {
        data.resize(qsizetype(size) * sizeof(InstanceTableEntry));
        auto* entries = reinterpret_cast<InstanceTableEntry*>(data.data());
        for (std::uint32_t i = 0; i < size; ++i) {
            const auto& p = points[i];
            // Identity scale/rotation plus translation, in Qt's documented
            // instance-table layout. Avoid 21 million quaternion conversions.
            entries[i] = {
                {1, 0, 0, p.xyz[0]},
                {0, 1, 0, p.xyz[1]},
                {0, 0, 1, p.xyz[2]},
                colors ? QVector4D(p.color[0] / 255.f, p.color[1] / 255.f, p.color[2] / 255.f, 1)
                       : QVector4D(1, 1, 1, 1),
                {}};
        }
        count = int(size);
        markDirty();
    }
};

static QPointer<Instances> cloud;
static QPointer<Instances> selected;
static QPointer<QQuick3DGeometry> quad;
static QPointer<QQuick3DGeometry> selectedQuad;
static QPointer<QQuickWindow> window;

// Rotate just four shared vertices to face the camera. Each instance still
// supplies its original XYZ translation: the cloud is never rotated/flattened.
// Size and orientation changes never touch the 21-million-entry instance table.
static void quadMesh(QQuick3DGeometry* geometry, float yaw, float pitch, float diameter) {
    const QVector3D right(std::cos(yaw), 0, -std::sin(yaw));
    const QVector3D facing(std::sin(yaw) * std::cos(pitch), std::sin(pitch),
                           std::cos(yaw) * std::cos(pitch));
    const auto up = QVector3D::crossProduct(facing, right);
    const float corners[][2] = {{-1, -1}, {1, -1}, {-1, 1}, {1, 1}};
    QByteArray bytes;
    for (const auto& corner : corners) {
        const auto p = (right * corner[0] + up * corner[1]) * diameter * .5f;
        const float vertex[] = {p.x(), p.y(), p.z(), (corner[0] + 1) * .5f, (corner[1] + 1) * .5f};
        bytes.append(reinterpret_cast<const char*>(vertex), sizeof(vertex));
    }
    const std::uint16_t indices[] = {0, 1, 2, 2, 1, 3};
    geometry->clear();
    geometry->setStride(20);
    geometry->setPrimitiveType(QQuick3DGeometry::PrimitiveType::Triangles);
    geometry->addAttribute(QQuick3DGeometry::Attribute::PositionSemantic, 0,
                           QQuick3DGeometry::Attribute::F32Type);
    geometry->addAttribute(QQuick3DGeometry::Attribute::TexCoordSemantic, 12,
                           QQuick3DGeometry::Attribute::F32Type);
    geometry->addAttribute(QQuick3DGeometry::Attribute::IndexSemantic, 0,
                           QQuick3DGeometry::Attribute::U16Type);
    geometry->setBounds(QVector3D(-1, -1, -1) * diameter, QVector3D(1, 1, 1) * diameter);
    geometry->setVertexData(bytes);
    geometry->setIndexData(QByteArray(reinterpret_cast<const char*>(indices), sizeof(indices)));
    geometry->update();
}

// Bake a camera-relative hemisphere light into one tiny shared RGBA texture.
// PrincipledMaterial's built-in alpha mask discards the square corners and
// writes depth only for the circle. No custom GPU shader or alpha sorting.
static QQuick3DTextureData* pointTexture() {
    constexpr int size = 128;
    QByteArray pixels(size * size * 4, char(0));
    auto* rgba = reinterpret_cast<std::uint8_t*>(pixels.data());
    const auto light = QVector3D(-.4f, .6f, 1).normalized();
    for (int y = 0; y < size; ++y)
        for (int x = 0; x < size; ++x) {
            const float nx = (x + .5f) * 2 / size - 1, ny = (y + .5f) * 2 / size - 1;
            const float r2 = nx * nx + ny * ny;
            const float nz = std::sqrt(std::max(0.f, 1 - r2));
            const float brightness =
                .5f + .5f * std::max(0.f, QVector3D::dotProduct(QVector3D(nx, ny, nz), light));
            const int offset = (y * size + x) * 4;
            rgba[offset] = rgba[offset + 1] = rgba[offset + 2] = std::uint8_t(brightness * 255);
            rgba[offset + 3] = r2 <= 1 ? 255 : 0;
        }
    auto* texture = new QQuick3DTextureData;
    texture->setSize(QSize(size, size));
    texture->setFormat(QQuick3DTextureData::RGBA8);
    texture->setHasTransparency(true);
    texture->setTextureData(pixels);
    return texture;
}

extern "C" void pc_native_install(void* rawEngine) {
    auto* engine = static_cast<QQmlEngine*>(rawEngine);
    cloud = new Instances;
    selected = new Instances;
    quad = new QQuick3DGeometry;
    selectedQuad = new QQuick3DGeometry;
    auto* texture = pointTexture();
    for (auto* object :
         {static_cast<QObject*>(cloud.data()), static_cast<QObject*>(selected.data()),
          static_cast<QObject*>(quad.data()), static_cast<QObject*>(selectedQuad.data()),
          static_cast<QObject*>(texture)})
        object->setParent(engine);
    quadMesh(quad, .65f, .4f, 1);
    quadMesh(selectedQuad, .65f, .4f, 1.4f);
    engine->rootContext()->setContextProperty("nativePointTexture", texture);
    engine->rootContext()->setContextProperty("nativeCloudInstances", cloud.data());
    engine->rootContext()->setContextProperty("nativeSelectionInstances", selected.data());
    engine->rootContext()->setContextProperty("nativeQuadGeometry", quad.data());
    engine->rootContext()->setContextProperty("nativeSelectedQuadGeometry", selectedQuad.data());
}

extern "C" void pc_native_upload(const Point* points, std::uint32_t count) {
    cloud->upload(points, count, true);
}

extern "C" void pc_native_selection(const Point* points, std::uint32_t count) {
    selected->upload(points, count, false);
}

extern "C" void pc_native_view(float yaw, float pitch, float diameter) {
    quadMesh(quad, yaw, pitch, diameter);
    quadMesh(selectedQuad, yaw, pitch, diameter * 1.4f);
}

extern "C" void pc_native_watch(void* rawEngine) {
    auto* engine = qobject_cast<QQmlApplicationEngine*>(static_cast<QQmlEngine*>(rawEngine));
    if (!engine || engine->rootObjects().isEmpty())
        return;
    window = qobject_cast<QQuickWindow*>(engine->rootObjects().first());
    if (!window)
        return;
    // The queued call runs QML on its GUI thread after the frame was presented.
    QObject::connect(
        window, &QQuickWindow::frameSwapped, window,
        [] {
            if (window)
                QMetaObject::invokeMethod(window, "framePresented", Qt::DirectConnection);
        },
        Qt::QueuedConnection);
}

extern "C" bool pc_native_capture(const char* path) {
    return window && window->grabWindow().save(QString::fromUtf8(path));
}

extern "C" void pc_native_request_frame() {
    if (window)
        window->update();
}
