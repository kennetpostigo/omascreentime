import QtQuick
import qs.Commons

Item {
  id: root

  property real value: 0
  property real total: 1
  property color foreground: Color.popups.text
  property color fill: Color.accent
  property bool danger: false

  implicitHeight: Style.space(5)

  readonly property real frac: {
    var t = Number(total)
    var v = Number(value)
    if (!(t > 0) || !isFinite(v)) return 0
    return Math.max(0, Math.min(1, v / t))
  }

  Rectangle {
    anchors.fill: parent
    radius: height / 2
    color: Util.alpha(root.foreground, 0.10)
  }

  Rectangle {
    width: Math.max(root.frac > 0 ? height : 0, parent.width * root.frac)
    height: parent.height
    radius: height / 2
    color: root.danger && root.frac < 1 ? Color.urgent : root.fill
    opacity: 0.9
    Behavior on width { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
  }
}
