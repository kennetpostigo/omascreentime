import QtQuick
import qs.Commons
import "Format.js" as Format
import "OverlayModel.js" as Model

Item {
  id: root

  property var overlay: null
  property color foreground: Color.popups.text
  implicitHeight: Style.space(56)

  readonly property var week: overlay && overlay.view ? (overlay.view.week || []) : []
  readonly property real maxMs: Model.weekMax(week)

  function shortLabel(row) {
    var raw = String(row && row.label ? row.label : "")
    if (raw.length <= 2) return raw
    return raw.substring(0, 2)
  }

  function isWeekend(row) {
    var raw = String(row && row.label ? row.label : "")
    return raw === "Sat" || raw === "Sun" || raw === "Sa" || raw === "Su"
  }

  Column {
    anchors.fill: parent
    spacing: Style.space(4)

    Row {
      width: parent.width
      height: parent.height - hint.implicitHeight - Style.space(4)
      spacing: Style.space(5)

      Repeater {
        model: root.week

        Item {
          required property var modelData
          width: (parent.width - (root.week.length - 1) * Style.space(5)) / Math.max(1, root.week.length)
          height: parent.height

          readonly property bool weekend: modelData.isWeekend === true || root.isWeekend(modelData)
          readonly property real frac: {
            var max = root.maxMs
            var ms = Number(modelData.ms) || 0
            if (max <= 0) return 0
            return Math.max(ms > 0 ? 0.08 : 0, ms / max)
          }

          Rectangle {
            id: bar
            width: Math.max(Style.space(7), parent.width * 0.46)
            height: Math.max(Style.space(3), (parent.height - label.implicitHeight - Style.space(5)) * parent.frac)
            radius: width / 2
            anchors.bottom: label.top
            anchors.bottomMargin: Style.space(3)
            anchors.horizontalCenter: parent.horizontalCenter
            color: modelData.isToday ? Color.accent : root.foreground
            opacity: modelData.isToday ? 0.95 : (dayMouse.containsMouse ? 0.5 : (parent.weekend ? 0.32 : 0.2))
            Behavior on height { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
            Behavior on opacity { NumberAnimation { duration: 120 } }
          }

          Text {
            id: label
            anchors.bottom: parent.bottom
            anchors.horizontalCenter: parent.horizontalCenter
            text: root.shortLabel(modelData)
            color: root.foreground
            opacity: modelData.isToday ? 0.9 : (parent.weekend ? 0.55 : 0.4)
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            font.bold: modelData.isToday === true
          }

          MouseArea {
            id: dayMouse
            anchors.fill: parent
            hoverEnabled: true
            onEntered: if (overlay) overlay.weekHint = (modelData.isToday ? "Today" : (modelData.label || "")) + " · " + Format.fmt(modelData.ms)
            onExited: if (overlay && overlay.weekHint.indexOf(String(modelData.label || "")) === 0) overlay.weekHint = ""
          }
        }
      }
    }

    Text {
      id: hint
      width: parent.width
      text: overlay && overlay.weekHint ? overlay.weekHint : "Last 7 days"
      color: root.foreground
      opacity: 0.4
      font.family: Style.font.family
      font.pixelSize: Style.font.caption
      elide: Text.ElideRight
    }
  }
}
