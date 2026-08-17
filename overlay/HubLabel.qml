import QtQuick
import qs.Commons
import "Format.js" as Format

Item {
  id: root

  property var overlay: null
  property color foreground: Color.popups.text

  readonly property var hovered: {
    if (!overlay) return null
    void overlay.hoverTick
    if (!overlay.hoverId) return null
    if (overlay.hoverSlice) return overlay.hoverSlice
    var rows = overlay.apps || []
    for (var i = 0; i < rows.length; i++) {
      if (rows[i].id === overlay.hoverId)
        return rows[i]
    }
    return null
  }

  Column {
    anchors.centerIn: parent
    width: parent.width * 0.62
    spacing: Style.space(1)

    Text {
      width: parent.width
      text: root.hovered ? (root.hovered.id === "other" ? "Other" : (root.hovered.name || root.hovered.id || "")) : "TODAY"
      color: root.foreground
      font.family: Style.font.family
      font.pixelSize: Style.font.bodySmall
      font.bold: root.hovered !== null
      horizontalAlignment: Text.AlignHCenter
      elide: Text.ElideRight
    }

    Text {
      width: parent.width
      text: Format.fmt(root.hovered ? root.hovered.ms : (overlay && overlay.view ? overlay.view.todayMs : 0))
      color: root.foreground
      opacity: 0.55
      font.family: Style.font.family
      font.pixelSize: Style.font.caption
      font.bold: true
      horizontalAlignment: Text.AlignHCenter
      elide: Text.ElideRight
    }
  }
}
