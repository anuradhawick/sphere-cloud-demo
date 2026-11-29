import QtQuick
import QtQuick.Controls
import pc_qt

ApplicationWindow {
    id: root
    width: 1200
    height: 930
    visible: true
    title: "Point cloud · Qt Bridge Rust"
    color: "#090c11"
    property real yaw: 0.65
    property real pitch: 0.4
    property real distance: 5400
    property real panX: 0
    property real panY: 0
    property int version: 0
    property real minPixels: 5
    property real diameterMm: 1
    property string stats: ""
    property string tip: ""
    property int selectedCount: 0
    property int contextId: -1
    property string contextInfo: ""
    // Preserve the pending frame's deadline under continuous input.
    function redraw() {
        if (!renderTimer.running)
            renderTimer.start();
    }
    function selectPoint(id, additive) {
        selectedCount = Backend.select_id(id, additive);
        redraw();
    }
    function reset() {
        yaw = 0.65;
        pitch = 0.4;
        distance = 5400;
        panX = 0;
        panY = 0;
        redraw();
    }
    Timer {
        id: renderTimer
        interval: 16
        onTriggered: {
            root.stats = Backend.render(Math.round(view.width), Math.round(view.height), root.yaw, root.pitch,
                                        root.distance, root.panX, root.panY, root.minPixels,
                                        root.diameterMm);
            root.version++;
            image.source = "image://cloud/" + root.version;
            root.tip = "";
        }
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
                text: "QT / POINT CLOUD"
                color: "white"
                font.bold: true
                anchors.verticalCenter: parent.verticalCenter
            }
            Button {
                text: "Reset view"
                onClicked: root.reset()
            }
            Button {
                objectName: "clearSelectionButton"
                text: "Clear selection"
                onClicked: root.selectPoint(-1, false)
            }
            Label {
                text: root.selectedCount + " selected"
                color: "#ffdb52"
                anchors.verticalCenter: parent.verticalCenter
            }
            Label {
                text: "Min diameter px"
                color: "#ccd5df"
                anchors.verticalCenter: parent.verticalCenter
            }
            ComboBox {
                model: [1, 3, 5, 9, 15]
                currentIndex: 2
                width: 80
                onActivated: {
                    root.minPixels = Number(currentText);
                    root.redraw();
                }
            }
            Label {
                text: "Diameter mm"
                color: "#ccd5df"
                anchors.verticalCenter: parent.verticalCenter
            }
            ComboBox {
                model: [1, 2, 5, 10]
                width: 80
                onActivated: {
                    root.diameterMm = Number(currentText);
                    root.redraw();
                }
            }
        }
        Label {
            text: "Click: select · Ctrl-click: toggle · Right-click: actions · Left drag: orbit · Right drag: pan · Wheel: zoom"
            color: "#ccd5df"
        }
        Label {
            text: root.stats
            color: "#aab8c8"
            font.pixelSize: 12
        }
    }
    Item {
        id: view
        anchors.top: tools.bottom
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        onWidthChanged: root.redraw()
        onHeightChanged: root.redraw()
        Image {
            id: image
            anchors.fill: parent
            cache: false
            smooth: false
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
                                           root.redraw();
                                       }
                                       previousX = event.x;
                                       previousY = event.y;
                                   } else
                                   root.tip = Backend.pick(event.x, event.y, width, height);
                               }
            onReleased: event => {
                            if (dragged)
                            return;
                            let id = Backend.pick_id(event.x, event.y, width, height);
                            if (event.button === Qt.LeftButton)
                            root.selectPoint(id, (event.modifiers & Qt.ControlModifier) !== 0);
                            else {
                                root.contextId = id;
                                root.contextInfo = Backend.pick(event.x, event.y, width, height);
                                contextMenu.popup(event.x, event.y);
                            }
                        }
            onCanceled: dragged = true
            onWheel: event => {
                         root.distance = Math.max(150, Math.min(30000, root.distance * Math.exp(
                                                                    -event.angleDelta.y * 0.0015)));
                         root.redraw();
                         event.accepted = true;
                     }
            onExited: root.tip = ""
            Menu {
                id: contextMenu
                objectName: "pointContextMenu"
                MenuItem {
                    text: root.contextId >= 0 ? root.contextInfo : "No point under cursor"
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
    Component.onCompleted: root.redraw()
}
