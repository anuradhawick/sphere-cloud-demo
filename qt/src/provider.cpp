#include <QImage>
#include <QQmlEngine>
#include <QQuickImageProvider>

class CloudProvider : public QQuickImageProvider {
  public:
    QImage image;

    CloudProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}

    QImage requestImage(const QString&, QSize* size, const QSize&) override {
        if (size)
            *size = image.size();
        return image;
    }
};

static CloudProvider* provider = nullptr;

extern "C" void pc_install(void* engine) {
    provider = new CloudProvider;
    static_cast<QQmlEngine*>(engine)->addImageProvider("cloud", provider);
}

extern "C" void pc_update(const unsigned char* data, unsigned w, unsigned h) {
    provider->image = QImage(data, w, h, w * 4, QImage::Format_RGBA8888).copy();
}
