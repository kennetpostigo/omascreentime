import QtQuick
import qs.Commons
import "Format.js" as Format

Item {
  id: root

  property var overlay: null
  property color foreground: Color.popups.text
  visible: overlay && overlay.tab === "week"
  implicitHeight: visible ? column.implicitHeight : 0

  readonly property var week: overlay && overlay.view ? (overlay.view.week || []) : []
  readonly property var goals: overlay && overlay.view ? (overlay.view.goals || {}) : ({})

  Column {
    id: column
    width: parent.width
    spacing: Style.space(12)

    WeekStrip {
      width: parent.width
      overlay: root.overlay
      foreground: root.foreground
    }

    Text {
      width: parent.width
      text: {
        var g = root.goals
        if (!g || !g.dailyMin) return "No daily goal · set one in Goals"
        return (g.weekHits || 0) + " of 7 days hit  ·  streak " + (g.streak || 0)
      }
      color: root.foreground
      opacity: 0.45
      font.family: Style.font.family
      font.pixelSize: Style.font.caption
    }

    Repeater {
      model: root.week

      Rectangle {
        required property var modelData
        width: column.width
        implicitHeight: Style.space(28)
        radius: Style.cornerRadius
        color: modelData.isToday ? Util.alpha(root.foreground, 0.06) : "transparent"
        Behavior on color { ColorAnimation { duration: 140 } }

        readonly property bool weekend: modelData.isWeekend === true
        readonly property bool met: modelData.met === true
        readonly property bool hasGoal: overlay && overlay.view && overlay.view.goals && Number(overlay.view.goals.dailyMin) > 0

        Text {
          anchors.left: parent.left
          anchors.leftMargin: Style.space(8)
          anchors.verticalCenter: parent.verticalCenter
          text: (modelData.isToday ? "Today" : String(modelData.label || ""))
            + (parent.weekend && !modelData.isToday ? "  ·  weekend" : "")
          color: root.foreground
          opacity: modelData.isToday ? 1 : (parent.weekend ? 0.72 : 0.58)
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
          font.bold: modelData.isToday === true
        }

        Rectangle {
          visible: parent.hasGoal
          anchors.right: timeText.left
          anchors.rightMargin: Style.space(10)
          anchors.verticalCenter: parent.verticalCenter
          implicitWidth: markText.implicitWidth + Style.space(10)
          implicitHeight: markText.implicitHeight + Style.space(4)
          radius: height / 2
          color: parent.met ? Util.alpha(Color.accent, 0.18) : Util.alpha(Color.urgent, 0.14)

          Text {
            id: markText
            anchors.centerIn: parent
            text: parent.parent.met ? "hit" : "miss"
            color: parent.parent.met ? root.foreground : Color.urgent
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            font.bold: true
          }
        }

        Text {
          id: timeText
          anchors.right: parent.right
          anchors.rightMargin: Style.space(8)
          anchors.verticalCenter: parent.verticalCenter
          text: Format.fmt(modelData.ms)
          color: root.foreground
          opacity: 0.8
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
        }
      }
    }
  }
}
