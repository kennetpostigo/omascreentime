import QtQuick
import qs.Commons
import qs.Ui

Item {
  id: root

  property var overlay: null
  property color foreground: Color.popups.text

  readonly property var rows: {
    var list = []
    var src = overlay && overlay.view ? (overlay.view.insights || []) : []
    var i
    var hasGoal = false
    for (i = 0; i < src.length; i++) {
      list.push(src[i])
      if (String(src[i].label || "") === "Daily goal") hasGoal = true
    }
    if (!hasGoal) {
      var mins = overlay && typeof overlay.goalMin === "function" ? overlay.goalMin() : 0
      list.push({
        label: "Daily goal",
        value: mins > 0 ? (mins + " min · click to change") : "not set · click to set"
      })
    }
    return list
  }
  visible: overlay && overlay.patternsOpen
  implicitHeight: visible ? column.implicitHeight : 0

  Column {
    id: column
    width: parent.width
    spacing: Style.space(8)

    PanelSeparator {
      width: parent.width
      foreground: root.foreground
    }

    Repeater {
      model: root.rows

      Item {
        required property var modelData
        width: column.width
        implicitHeight: Math.max(labelText.implicitHeight, valueText.implicitHeight)

        readonly property bool isGoal: String(modelData.label || "") === "Daily goal"
        readonly property bool hot: goalMouse.containsMouse && isGoal

        Text {
          id: labelText
          text: String(modelData.label || "")
          color: parent.hot ? Color.accent : root.foreground
          opacity: parent.hot ? 1 : 0.55
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
          anchors.left: parent.left
          anchors.verticalCenter: parent.verticalCenter
        }

        Text {
          id: valueText
          text: String(modelData.value || "")
          color: parent.hot ? Color.accent : root.foreground
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
          anchors.right: parent.right
          anchors.verticalCenter: parent.verticalCenter
          elide: Text.ElideRight
          width: parent.width * 0.62
          horizontalAlignment: Text.AlignRight
        }

        MouseArea {
          id: goalMouse
          anchors.fill: parent
          hoverEnabled: true
          enabled: parent.isGoal
          cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
          onClicked: if (overlay) overlay.cycleGoal()
        }
      }
    }

    WeekStrip {
      width: parent.width
      overlay: root.overlay
      foreground: root.foreground
      visible: overlay && overlay.view && overlay.view.week && overlay.view.week.length
    }
  }
}
