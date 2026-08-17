import QtQuick
import qs.Commons

Item {
  id: root

  property var overlay: null
  property color foreground: Color.popups.text
  implicitHeight: Style.space(18)

  readonly property string text: {
    if (!overlay) return ""
    if (overlay.error) return overlay.error
    if (overlay.weekHint) return overlay.weekHint
    if (overlay.missingBinary) return "tracker missing · run ./scripts/build.sh"
    if (!overlay.daemon && overlay.view) return "offline snapshot"
    if (overlay.locked) return "paused · locked"
    if (overlay.idle) return "paused · idle"
    if (overlay.tracking && overlay.activeLabel)
      return "tracking · " + overlay.activeLabel
    if (overlay.view && overlay.view.todayMs > 0) return "paused"
    return "waiting for focus"
  }

  Text {
    anchors.fill: parent
    verticalAlignment: Text.AlignVCenter
    text: root.text
    color: overlay && overlay.error ? Color.urgent : root.foreground
    opacity: overlay && overlay.error ? 1 : 0.4
    font.family: Style.font.family
    font.pixelSize: Style.font.caption
    elide: Text.ElideRight
  }
}
