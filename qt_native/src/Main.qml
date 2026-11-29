import QtQuick
import QtQuick.Controls
import QtQuick3D
import pc_qt_native

ApplicationWindow {
    id: root
    width: 1200
    height: 930
    visible: true
    title: "Point cloud · native Qt Quick 3D"
    color: "#090c11"

    property real yaw: 0.65
    property real pitch: 0.4
    property real distance: 5400
    property real panX: 0
    property real panY: 0
    property real minPixels: 0
    property real diameterMm: 1
    // World-space disk size. Optional pixel minimum is evaluated at the
    // orbit target; it enlarges the shared mesh, not 21 million transforms.
    property real pointDiameter: Math.max(diameterMm, minPixels * distance / (Math.max(1,
                                                                                       view.height)
                                                                              * 1.20710678))
    property bool initialized: false
    onPointDiameterChanged: syncQuad()
    onYawChanged: syncQuad()
    onPitchChanged: syncQuad()
    function syncQuad() {
        if (initialized)
            Backend.set_view(yaw, pitch, pointDiameter);
    }
    property int pointCount: 0
    property int selectedCount: 0
    property int contextId: -1
    property string tip: ""
    property string status: ""
    property string runMode: Backend.mode()
    property bool autoOrbit: false
    property int presented: 0
    property double lastFrame: 0
    property var intervals: []
    property bool finishing: false

    function reset() {
        yaw = 0.65;
        pitch = 0.4;
        distance = 5400;
        panX = 0;
        panY = 0;
    }
    function pickAt(x, y) {
        return Backend.pick_id(x, y, view.width, view.height, yaw, pitch, distance, panX, panY,
                               pointDiameter);
    }
    function selectPoint(id, additive) {
        selectedCount = Backend.select_id(id, additive);
    }
    function framePresented() {
        if (finishing)
            return;
        presented++;
        let now = Date.now();
        if (presented === 3)
            console.info("QT_NATIVE viewport ready: " + pointCount + " points");
        if (runMode === "smoke" && presented >= 3) {
            finishing = true;
            Backend.finish("");
            Qt.quit();
            return;
        }
        if (runMode === "bench") {
            if (presented > 2)
                intervals.push(now - lastFrame);
            if (presented >= 34) {
                finishing = true;
                Backend.finish(intervals.join(","));
                Qt.quit();
                return;
            }
            yaw += 0.035;
        }
        lastFrame = now;
        if (presented < 3)
            Backend.request_frame();
    }
    Timer {
        interval: 250
        running: true
        repeat: true
        onTriggered: root.status = Backend.stats()
    }
    FrameAnimation {
        running: root.autoOrbit && root.runMode === "interactive"
        onTriggered: root.yaw += frameTime * 0.25
    }

    Column {
        id: tools
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        spacing: 6
        padding: 10
        Row {
            spacing: 12
            Label {
                text: "QT NATIVE / POINT CLOUD"
                color: "white"
                font.bold: true
                anchors.verticalCenter: parent.verticalCenter
            }
            Button {
                text: "Reset view"
                onClicked: root.reset()
            }
            Button {
                text: "Clear selection"
                onClicked: root.selectPoint(-1, false)
            }
            Label {
                text: root.selectedCount + " selected"
                color: "#ffdb52"
                anchors.verticalCenter: parent.verticalCenter
            }
            CheckBox {
                text: "Auto orbit"
                onToggled: root.autoOrbit = checked
            }
        }
        Row {
            spacing: 12
            Label {
                text: "Min px (at target)"
                color: "#ccd5df"
                anchors.verticalCenter: parent.verticalCenter
            }
            ComboBox {
                model: [0, 1, 3, 5, 9, 15]
                currentIndex: 0
                width: 80
                onActivated: root.minPixels = Number(currentText)
            }
            Label {
                text: "Point diameter mm"
                color: "#ccd5df"
                anchors.verticalCenter: parent.verticalCenter
            }
            ComboBox {
                model: [1, 2, 3, 5, 10, 20]
                width: 80
                onActivated: root.diameterMm = Number(currentText)
            }
            Label {
                text: "Shaded circular quads · 0 min px preserves physical size"
                color: "#aab8c8"
                anchors.verticalCenter: parent.verticalCenter
            }
        }
        Label {
            text: "Click: select · Ctrl-click: toggle · Right-click: actions · Left drag: orbit · Right drag: pan · Wheel: zoom"
            color: "#ccd5df"
        }
        Label {
            text: root.pointCount + " points · Qt " + view.renderStats.graphicsApiName + " · "
                  + view.renderStats.fps + " FPS · frame " + view.renderStats.frameTime.toFixed(2)
                  + " ms · GPU " + (view.renderStats.lastCompletedGpuTime > 0
                                    ? view.renderStats.lastCompletedGpuTime.toFixed(2) + " ms" :
                                      "n/a")
            color: "#aab8c8"
            font.pixelSize: 12
        }
        Label {
            text: root.status
            color: "#aab8c8"
            font.pixelSize: 12
        }
    }

    View3D {
        id: view
        anchors.top: tools.bottom
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        environment: SceneEnvironment {
            backgroundMode: SceneEnvironment.Color
            clearColor: "#090c11"
            antialiasingMode: SceneEnvironment.NoAA
            depthPrePassEnabled: false
        }
        renderStats.extendedDataCollectionEnabled: true
        camera: nativeCamera
        Node {
            // Same orbit basis and target as cloud-core::Camera.
            position: Qt.vector3d(300 + Math.cos(root.yaw) * root.panX - Math.sin(root.yaw) * Math.sin(
                                      root.pitch) * root.panY, Math.cos(root.pitch) * root.panY, -Math.sin(
                                      root.yaw) * root.panX - Math.cos(root.yaw) * Math.sin(root.pitch)
                                  * root.panY)
            eulerRotation: Qt.vector3d(-root.pitch * 180 / Math.PI, root.yaw * 180 / Math.PI, 0)
            PerspectiveCamera {
                id: nativeCamera
                z: root.distance
                clipNear: 10
                clipFar: 60000
                fieldOfView: 45
                fieldOfViewOrientation: PerspectiveCamera.Vertical
            }
        }
        Texture {
            id: pointTexture
            textureData: nativePointTexture
            minFilter: Texture.Linear
            magFilter: Texture.Linear
            tilingModeHorizontal: Texture.ClampToEdge
            tilingModeVertical: Texture.ClampToEdge
        }
        Model {
            geometry: nativeQuadGeometry
            instancing: nativeCloudInstances
            castsShadows: false
            receivesShadows: false
            materials: PrincipledMaterial {
                lighting: PrincipledMaterial.NoLighting
                baseColor: "white"
                baseColorMap: pointTexture
                alphaMode: PrincipledMaterial.Mask
                alphaCutoff: 0.5
                cullMode: Material.NoCulling
            }
        }
        Model {
            visible: root.selectedCount > 0
            geometry: nativeSelectedQuadGeometry
            instancing: nativeSelectionInstances
            castsShadows: false
            receivesShadows: false
            // Draw the coplanar selected disks last, with normal depth testing.
            depthBias: 1000000
            materials: PrincipledMaterial {
                lighting: PrincipledMaterial.NoLighting
                baseColor: "#ffd114"
                baseColorMap: pointTexture
                alphaMode: PrincipledMaterial.Mask
                alphaCutoff: 0.5
                cullMode: Material.NoCulling
            }
        }
        MouseArea {
            id: mouse
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            property real previousX: 0
            property real previousY: 0
            property real pressX: 0
            property real pressY: 0
            property bool dragged: false
            onPressed: event => {
                           previousX = pressX = event.x;
                           previousY = pressY = event.y;
                           dragged = false;
                           root.tip = "";
                           contextMenu.close();
                       }
            onPositionChanged: event => {
                                   if (pressed) {
                                       let dx = event.x - previousX, dy = event.y - previousY;
                                       if (Math.hypot(event.x - pressX, event.y - pressY) > 4)
                                       dragged = true;
                                       if (dragged) {
                                           if (pressedButtons & Qt.LeftButton) {
                                               root.yaw -= dx * 0.008;
                                               root.pitch = Math.max(-1.5, Math.min(1.5, root.pitch
                                                                                    + dy * 0.008));
                                           } else {
                                               let scale = root.distance * 0.83 / height;
                                               root.panX -= dx * scale;
                                               root.panY += dy * scale;
                                           }
                                       }
                                       previousX = event.x;
                                       previousY = event.y;
                                   } else
                                   root.tip = Backend.describe(root.pickAt(event.x, event.y));
                               }
            onReleased: event => {
                            if (dragged)
                            return;
                            let id = root.pickAt(event.x, event.y);
                            if (event.button === Qt.LeftButton)
                            root.selectPoint(id, (event.modifiers & Qt.ControlModifier) !== 0);
                            else {
                                root.contextId = id;
                                contextMenu.popup(event.x, event.y);
                            }
                        }
            onCanceled: dragged = true
            onWheel: event => {
                         root.distance = Math.max(150, Math.min(30000, root.distance * Math.exp(
                                                                    -event.angleDelta.y * 0.0015)));
                         event.accepted = true;
                     }
            onExited: root.tip = ""
            Menu {
                id: contextMenu
                MenuItem {
                    text: root.contextId >= 0 ? Backend.describe(root.contextId) :
                                                "No point under cursor"
                    enabled: false
                }
                MenuItem {
                    text: "Select only this point"
                    enabled: root.contextId >= 0
                    onTriggered: root.selectPoint(root.contextId, false)
                }
                MenuItem {
                    text: "Toggle in selection"
                    enabled: root.contextId >= 0
                    onTriggered: root.selectPoint(root.contextId, true)
                }
                MenuItem {
                    text: "Clear selection"
                    onTriggered: root.selectPoint(-1, false)
                }
            }
            ToolTip {
                visible: root.tip.length > 0 && !mouse.pressed && !contextMenu.visible
                text: root.tip
                x: Math.max(0, Math.min(mouse.mouseX + 16, mouse.width - 400))
                y: Math.max(0, mouse.mouseY - 35)
            }
        }
    }
    Component.onCompleted: {
        root.pointCount = Backend.initialize();
        root.initialized = true;
        root.syncQuad();
        root.status = Backend.stats();
    }
}
