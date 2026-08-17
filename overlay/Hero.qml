import QtQuick
import qs.Commons
import "Format.js" as Format

Item {
  id: root

  property var overlay: null
  property color foreground: Color.popups.text

  implicitHeight: Math.max(iconLabel.implicitHeight, titleCol.implicitHeight, tabBar.height) + Style.space(8)

  readonly property string words: {
    if (!overlay || !overlay.view) return "0 MINUTES"
    return overlay.view.words || Format.fmtWords(overlay.view.todayMs)
  }

  readonly property string statusLine: {
    var base = root.words
    if (!overlay) return base
    if (overlay.locked) return base + "  ·  locked"
    if (overlay.idle) return base + "  ·  idle"
    if (overlay.tracking && overlay.activeLabel) return base + "  ·  " + overlay.activeLabel
    return base
  }

  Text {
    id: iconLabel
    text: "󰔟"
    color: root.foreground
    font.family: Style.font.family
    font.pixelSize: Style.font.display
    anchors.left: parent.left
    anchors.verticalCenter: parent.verticalCenter
    anchors.verticalCenterOffset: Math.ceil(font.pixelSize * 0.15 / 2)
  }

  Column {
    id: titleCol
    anchors.left: iconLabel.right
    anchors.leftMargin: Style.space(10)
    anchors.right: tabBar.left
    anchors.rightMargin: Style.space(12)
    anchors.verticalCenter: parent.verticalCenter
    spacing: 1

    Text {
      width: parent.width
      text: "Screen Time"
      color: root.foreground
      font.family: Style.font.family
      font.pixelSize: Style.font.title
      font.bold: true
      elide: Text.ElideRight
    }

    Text {
      width: parent.width
      text: root.statusLine
      color: root.foreground
      opacity: 0.48
      font.family: Style.font.family
      font.pixelSize: Style.font.caption
      font.bold: true
      font.letterSpacing: 1.05
      elide: Text.ElideRight
    }
  }

  Rectangle {
    id: tabBar
    anchors.right: parent.right
    anchors.verticalCenter: parent.verticalCenter
    height: Style.space(26)
    width: tabRow.implicitWidth + 4
    radius: height / 2
    color: Util.alpha(root.foreground, 0.06)

    Row {
      id: tabRow
      anchors.centerIn: parent
      spacing: 2

      Repeater {
        model: [
          { id: "today", label: "Today" },
          { id: "week", label: "Week" },
          { id: "goals", label: "Goals" }
        ]

        Item {
          required property var modelData
          width: tabLabel.implicitWidth + Style.space(14)
          height: tabBar.height - 4

          readonly property bool on: overlay && overlay.tab === modelData.id

          Rectangle {
            anchors.fill: parent
            radius: height / 2
            color: parent.on ? Util.alpha(root.foreground, 0.14) : "transparent"
            Behavior on color { ColorAnimation { duration: 140; easing.type: Easing.OutCubic } }
          }

          Text {
            id: tabLabel
            anchors.centerIn: parent
            text: modelData.label
            color: root.foreground
            opacity: parent.on ? 0.95 : 0.4
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            font.bold: true
            Behavior on opacity { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
          }

          MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: if (overlay) overlay.setTab(modelData.id)
          }
        }
      }
    }
  }

  Rectangle {
    anchors.left: parent.left
    anchors.right: parent.right
    anchors.bottom: parent.bottom
    height: 1
    color: root.foreground
    opacity: 0.08
  }
}
