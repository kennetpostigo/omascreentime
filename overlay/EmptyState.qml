import QtQuick
import qs.Commons

Item {
  id: root

  property var overlay: null
  property color foreground: Color.popups.text

  readonly property bool show: {
    if (!overlay) return false
    if (overlay.error && !(overlay.apps && overlay.apps.length)) return true
    if (!overlay.loading && (!overlay.apps || overlay.apps.length === 0)) return true
    return false
  }

  visible: show
  z: 4

  Column {
    anchors.centerIn: parent
    width: parent.width * 0.82
    spacing: Style.space(8)

    Text {
      width: parent.width
      text: overlay && overlay.error ? "!" : "󰔟"
      color: overlay && overlay.error ? Color.urgent : root.foreground
      opacity: overlay && overlay.error ? 0.9 : 0.28
      font.family: Style.font.family
      font.pixelSize: Style.font.display
      horizontalAlignment: Text.AlignHCenter
    }

    Text {
      width: parent.width
      wrapMode: Text.Wrap
      horizontalAlignment: Text.AlignHCenter
      color: overlay && overlay.error ? Color.urgent : root.foreground
      font.family: Style.font.family
      font.pixelSize: Style.font.body
      font.bold: true
      text: {
        if (!overlay) return ""
        if (overlay.error) return overlay.error
        if (overlay.missingBinary) return "Tracker not built"
        return "Nothing counted yet"
      }
    }

    Text {
      width: parent.width
      wrapMode: Text.Wrap
      horizontalAlignment: Text.AlignHCenter
      color: root.foreground
      opacity: 0.42
      font.family: Style.font.family
      font.pixelSize: Style.font.caption
      visible: !overlay || !overlay.error
      text: overlay && overlay.missingBinary
        ? "Run ./scripts/build.sh in the plugin folder"
        : "Focus a window for at least 5 seconds"
    }
  }
}
