import QtQuick
import qs.Commons
import "Format.js" as Format
import "OverlayModel.js" as Model

Item {
  id: root

  property var overlay: null
  property color foreground: Color.popups.text
  property color selectedBackground: Util.alpha(Color.accent, 0.22)

  implicitHeight: column.implicitHeight

  readonly property bool anyHover: overlay && (overlay.hoverId !== "" || overlay.focusId !== "")

  Column {
    id: column
    width: parent.width
    spacing: Style.space(4)

    Repeater {
      model: overlay ? overlay.apps : []

      Item {
        required property var modelData
        required property int index
        width: column.width
        implicitHeight: Math.max(Style.space(20), Math.max(swatch.height, Math.max(appNameText.implicitHeight, appTimeText.implicitHeight)) + Style.space(4))

        readonly property bool pinned: overlay && overlay.focusId === modelData.id
        readonly property bool active: {
          if (!overlay || !modelData) return false
          void overlay.hoverTick
          return overlay.hoverId === modelData.id || overlay.focusId === modelData.id
        }
        readonly property string swatchColor: overlay ? (Model.fillForId(overlay.slices, modelData.id) || "") : ""
        readonly property string label: modelData.kind === "other" ? "Other" : String(modelData.name || modelData.id || "")

        Rectangle {
          anchors.fill: parent
          radius: Style.cornerRadius
          color: parent.active ? root.selectedBackground : "transparent"
          Behavior on color { ColorAnimation { duration: 110; easing.type: Easing.OutCubic } }
        }

        MouseArea {
          anchors.fill: parent
          hoverEnabled: true
          cursorShape: Qt.PointingHandCursor
          onEntered: if (overlay) overlay.syncSelection(modelData.id)
          onPositionChanged: if (overlay) overlay.syncSelection(modelData.id)
          onClicked: if (overlay) overlay.pinApp(modelData.id)
        }

        Rectangle {
          id: swatch
          width: Style.space(7)
          height: width
          radius: width / 2
          color: parent.swatchColor || Color.accent
          anchors.left: parent.left
          anchors.leftMargin: Style.space(4)
          anchors.verticalCenter: parent.verticalCenter
          opacity: !root.anyHover || parent.active ? 1 : 0.35
          Behavior on opacity { NumberAnimation { duration: 110 } }
        }

        Text {
          id: appNameText
          text: parent.label
          color: root.foreground
          opacity: parent.active ? 1 : (root.anyHover ? 0.38 : 0.6)
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
          font.bold: parent.active
          elide: Text.ElideRight
          width: parent.width - appTimeText.implicitWidth - Style.space(22)
          anchors.left: swatch.right
          anchors.leftMargin: Style.space(6)
          anchors.verticalCenter: parent.verticalCenter
        }

        Text {
          id: appTimeText
          text: Format.fmt(modelData.ms)
          color: root.foreground
          opacity: parent.active ? 0.9 : (root.anyHover ? 0.35 : 0.7)
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
          font.bold: parent.active
          anchors.right: parent.right
          anchors.rightMargin: Style.space(4)
          anchors.verticalCenter: parent.verticalCenter
          elide: Text.ElideRight
        }
      }
    }
  }
}
