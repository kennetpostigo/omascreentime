import QtQuick
import QtQuick.Controls as QQC
import qs.Commons
import qs.Ui

// Searchable app picker. Choose a known app, or type any identifier.
Item {
  id: root

  property string value: ""
  property var options: []
  property string placeholderText: "Search or type an app…"
  property color foreground: Color.popups.text
  property color background: Color.popups.background
  property color accent: Color.accent
  property string fontFamily: Style.font.family

  readonly property bool popupOpen: popup.opened
  readonly property var popupBorderSpec: Border.localOrSurfaceSpec("popups", "border", Color.popups.border, Color.popups.border, Style.normalBorderWidth)

  signal changed(string value)

  function optionValue(o) {
    return (o && typeof o === "object") ? String(o.value || o.id || "") : String(o)
  }
  function optionLabel(o) {
    if (!o) return ""
    if (typeof o === "object") return String(o.label || o.name || o.id || o.value || "")
    return String(o)
  }
  function optionDescription(o) {
    return (o && typeof o === "object" && o.description) ? String(o.description) : ""
  }

  function currentLabel() {
    if (!root.value) return ""
    for (var i = 0; i < options.length; i++) {
      if (optionValue(options[i]) === root.value) return optionLabel(options[i])
    }
    return root.value
  }

  function rowsForQuery(q) {
    var query = String(q || "").replace(/^\s+|\s+$/g, "")
    var ql = query.toLowerCase()
    var out = []
    var exact = false
    var i
    for (i = 0; i < options.length; i++) {
      var lbl = optionLabel(options[i])
      var val = optionValue(options[i])
      var desc = optionDescription(options[i])
      if (!ql || lbl.toLowerCase().indexOf(ql) !== -1 || val.toLowerCase().indexOf(ql) !== -1 || desc.toLowerCase().indexOf(ql) !== -1)
        out.push(options[i])
      if (ql && (val.toLowerCase() === ql || lbl.toLowerCase() === ql))
        exact = true
    }
    if (query && !exact)
      out.unshift({ value: query, label: query, description: "Use this identifier", custom: true })
    return out
  }

  property var filtered: []

  function recompute() {
    filtered = rowsForQuery(searchField.text)
  }

  function commit(v) {
    var id = String(v || "").replace(/^\s+|\s+$/g, "")
    if (!id) return
    root.value = id
    root.changed(id)
    popup.close()
  }

  function open() { popup.open() }
  function close() { popup.close() }
  function clear() { root.value = ""; searchField.text = "" }

  implicitWidth: Style.spacing.searchableDropdownWidth
  implicitHeight: Style.spacing.controlHeight

  onOptionsChanged: recompute()

  BorderSurface {
    id: trigger
    width: parent.width
    height: parent.height
    radius: Style.cornerRadius
    color: Style.controlFill(trigger.activeFocus || popup.opened, triggerHover.hovered, root.foreground, root.accent)
    borderSpec: Border.controlSpec((trigger.activeFocus || popup.opened) ? "focus" : (triggerHover.hovered ? "hover-cursor" : "normal"), root.foreground, root.accent)
    activeFocusOnTab: true

    HoverHandler { id: triggerHover }

    Text {
      anchors.left: parent.left
      anchors.right: chevron.left
      anchors.verticalCenter: parent.verticalCenter
      anchors.leftMargin: Style.spacing.controlPaddingX
      anchors.rightMargin: Style.spacing.md
      text: root.currentLabel() || root.placeholderText
      color: root.currentLabel() ? root.foreground : Qt.darker(root.foreground, 1.55)
      font.family: root.fontFamily
      font.pixelSize: Style.font.body
      elide: Text.ElideRight
    }

    Text {
      id: chevron
      anchors.right: parent.right
      anchors.verticalCenter: parent.verticalCenter
      anchors.rightMargin: Style.spacing.controlGap
      text: popup.opened ? "󰅃" : "󰅀"
      color: Qt.darker(root.foreground, 1.2)
      font.family: root.fontFamily
      font.pixelSize: Style.font.body
    }

    MouseArea {
      anchors.fill: parent
      cursorShape: Qt.PointingHandCursor
      onClicked: {
        trigger.forceActiveFocus()
        popup.opened ? popup.close() : popup.open()
      }
    }

    Keys.onPressed: function(event) {
      if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter
          || event.key === Qt.Key_Space || event.key === Qt.Key_Down) {
        popup.opened ? popup.close() : popup.open()
        event.accepted = true
      } else if (event.key === Qt.Key_Escape && popup.opened) {
        popup.close()
        event.accepted = true
      }
    }

    QQC.Popup {
      id: popup
      x: 0
      y: trigger.height + Style.spacing.xxs
      width: Math.max(trigger.width, Style.space(220))
      implicitHeight: Math.max(Style.space(120), Math.min(resultList.contentHeight + Style.space(52), Style.space(220)))
      padding: Style.spacing.hairline
      focus: true

      background: BorderSurface {
        color: root.background
        borderSpec: root.popupBorderSpec
        radius: Style.cornerRadius
      }

      onOpened: {
        searchField.text = root.value || ""
        root.recompute()
        Qt.callLater(function() { searchField.forceActiveFocus(); searchField.selectAll() })
      }

      contentItem: Column {
        spacing: 0

        TextField {
          id: searchField
          width: parent.width
          placeholderText: "Type an app id…"
          foreground: root.foreground
          accent: root.accent
          font.pixelSize: Style.font.body
          onTextChanged: {
            root.recompute()
            if (resultList.count > 0) resultList.currentIndex = 0
          }
          Keys.onPressed: function(event) {
            if (event.key === Qt.Key_Escape) {
              popup.close(); event.accepted = true
            } else if (event.key === Qt.Key_Down) {
              if (resultList.count > 0) {
                resultList.currentIndex = 0
                resultList.forceActiveFocus()
              }
              event.accepted = true
            } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
              var typed = String(searchField.text || "").replace(/^\s+|\s+$/g, "")
              if (resultList.count > 0)
                resultList.selectCurrent()
              else if (typed)
                root.commit(typed)
              event.accepted = true
            }
          }
        }

        Rectangle {
          width: parent.width
          height: 1
          color: Util.alpha(root.foreground, 0.10)
        }

        ListView {
          id: resultList
          width: parent.width
          height: Math.max(Style.space(72), popup.height - searchField.height - 1)
          clip: true
          boundsBehavior: Flickable.StopAtBounds
          model: root.filtered
          currentIndex: 0
          spacing: 1

          function selectCurrent() {
            if (currentIndex < 0 || currentIndex >= root.filtered.length) {
              var typed = String(searchField.text || "").replace(/^\s+|\s+$/g, "")
              if (typed) root.commit(typed)
              return
            }
            root.commit(root.optionValue(root.filtered[currentIndex]))
          }

          Keys.onPressed: function(event) {
            if (event.key === Qt.Key_Escape) { popup.close(); event.accepted = true }
            else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { selectCurrent(); event.accepted = true }
            else if (event.key === Qt.Key_Up && currentIndex <= 0) { searchField.forceActiveFocus(); event.accepted = true }
          }

          delegate: Rectangle {
            required property var modelData
            required property int index
            width: resultList.width
            height: Style.spacing.popupRowHeight
            radius: Style.cornerRadius
            color: resultList.currentIndex === index ? Util.alpha(root.accent, 0.18) : "transparent"

            MouseArea {
              anchors.fill: parent
              hoverEnabled: true
              onEntered: resultList.currentIndex = index
              onClicked: root.commit(root.optionValue(modelData))
            }

            Column {
              anchors.left: parent.left
              anchors.right: parent.right
              anchors.verticalCenter: parent.verticalCenter
              anchors.leftMargin: Style.spacing.controlPaddingX
              anchors.rightMargin: Style.spacing.controlPaddingX
              spacing: 0

              Text {
                width: parent.width
                text: root.optionLabel(modelData)
                color: root.foreground
                font.family: root.fontFamily
                font.pixelSize: Style.font.bodySmall
                elide: Text.ElideRight
              }

              Text {
                visible: root.optionDescription(modelData) !== ""
                width: parent.width
                text: root.optionDescription(modelData)
                color: root.foreground
                opacity: 0.45
                font.family: root.fontFamily
                font.pixelSize: Style.font.caption
                elide: Text.ElideRight
              }
            }
          }

          Text {
            anchors.centerIn: parent
            visible: resultList.count === 0
            text: searchField.text ? "Enter to use “" + searchField.text + "”" : "No apps yet"
            color: Qt.darker(root.foreground, 1.5)
            font.family: root.fontFamily
            font.pixelSize: Style.font.caption
          }
        }
      }
    }
  }
}
