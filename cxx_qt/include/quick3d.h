#pragma once

#include <QtQuick3D/QQuick3DGeometry>
#include <QtQuick3D/QQuick3DInstancing>
#include <QtQuick3D/QQuick3DTextureData>

using PrimitiveType = QQuick3DGeometry::PrimitiveType;
using AttributeSemantic = QQuick3DGeometry::Attribute::Semantic;
using AttributeType = QQuick3DGeometry::Attribute::ComponentType;
using TextureFormat = QQuick3DTextureData::Format;

// The Rust instance buffer stores five packed rows of four floats.
static_assert(sizeof(QQuick3DInstancing::InstanceTableEntry) == 20 * sizeof(float));

// CXX-Qt's generated QObject constructors take QObject*, while Quick 3D
// constructors take QQuick3DObject*. Preserve the Qt object parent in either case.
template <typename T> class Quick3DBase : public T {
  public:
    explicit Quick3DBase(QObject* parent) : T(qobject_cast<QQuick3DObject*>(parent)) {
        if (parent && this->parent() != parent)
            this->QObject::setParent(parent);
    }
};

using GeometryBase = Quick3DBase<QQuick3DGeometry>;
using InstancingBase = Quick3DBase<QQuick3DInstancing>;
using TextureDataBase = Quick3DBase<QQuick3DTextureData>;
