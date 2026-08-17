import QtQuick
import qs.Commons
import qs.Ui
import "Format.js" as Format

Item {
  id: root

  property var overlay: null
  property color foreground: Color.popups.text
  visible: overlay && overlay.tab === "goals"
  implicitHeight: visible ? column.implicitHeight : 0
  readonly property bool pickerOpen: addPicker.popupOpen

  readonly property var goals: overlay && overlay.view ? (overlay.view.goals || {}) : ({})
  readonly property var appGoals: goals.apps || []
  readonly property var knownApps: overlay && overlay.view ? (overlay.view.knownApps || []) : []
  readonly property var todayApps: overlay ? (overlay.apps || []) : []

  readonly property var pickerOptions: {
    var have = {}
    var i
    for (i = 0; i < root.appGoals.length; i++)
      have[String(root.appGoals[i].id || "")] = true
    var seen = {}
    var out = []
    function pushApp(id, name, desc) {
      id = String(id || "")
      if (!id || id === "other" || have[id] || seen[id]) return
      seen[id] = true
      out.push({
        value: id,
        label: name || id,
        description: desc || ""
      })
    }
    for (i = 0; i < root.todayApps.length; i++)
      pushApp(root.todayApps[i].id, root.todayApps[i].name || root.todayApps[i].id, "Used today")
    for (i = 0; i < root.knownApps.length; i++)
      pushApp(root.knownApps[i].id, root.knownApps[i].name || root.knownApps[i].id, "Seen before")
    return out
  }

  function minutesFromField(field) {
    if (!field) return 60
    var spin = field.field
    if (spin) {
      if (typeof spin.value === "number" && isFinite(spin.value))
        return Math.max(1, Math.round(spin.value))
      var typed = parseInt(String(spin.displayText || ""), 10)
      if (isFinite(typed)) return Math.max(1, typed)
    }
    var fallback = Number(field.value)
    return isFinite(fallback) && fallback > 0 ? fallback : 60
  }

  function addSelected() {
    var id = String(addPicker.value || "").replace(/^\s+|\s+$/g, "")
    if (!id || !overlay) return
    overlay.setAppGoal(id, minutesFromField(addMin))
    addPicker.clear()
  }

  Column {
    id: column
    width: parent.width
    spacing: Style.space(12)

    Row {
      width: parent.width
      spacing: Style.space(6)

      Repeater {
        model: [
          { k: "Hit", v: String(Number(root.goals.weekHits) || 0) + "/7" },
          { k: "Miss", v: String(Number(root.goals.weekMisses) || 0) },
          { k: "Streak", v: String(Number(root.goals.streak) || 0) },
          { k: "Best", v: String(Number(root.goals.best) || 0) }
        ]

        Rectangle {
          required property var modelData
          width: (column.width - Style.space(6) * 3) / 4
          implicitHeight: Style.space(38)
          radius: Style.cornerRadius
          color: Util.alpha(root.foreground, 0.05)

          Column {
            anchors.centerIn: parent
            spacing: 1
            Text {
              anchors.horizontalCenter: parent.horizontalCenter
              text: modelData.v
              color: root.foreground
              font.family: Style.font.family
              font.pixelSize: Style.font.body
              font.bold: true
            }
            Text {
              anchors.horizontalCenter: parent.horizontalCenter
              text: modelData.k
              color: root.foreground
              opacity: 0.42
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              font.bold: true
              font.letterSpacing: 0.6
            }
          }
        }
      }
    }

    Rectangle {
      width: parent.width
      implicitHeight: dailyCol.implicitHeight + Style.space(16)
      radius: Style.cornerRadius
      color: Util.alpha(root.foreground, 0.045)

      Column {
        id: dailyCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        anchors.margins: Style.space(10)
        spacing: Style.space(8)

        Row {
          width: parent.width
          spacing: Style.space(8)

          Column {
            width: parent.width - dailyField.implicitWidth - parent.spacing
            spacing: 2

            Text {
              text: "Daily total"
              color: root.foreground
              font.family: Style.font.family
              font.pixelSize: Style.font.bodySmall
              font.bold: true
            }

            Text {
              text: {
                var g = root.goals
                if (!g || !g.dailyMin) return "No cap · set minutes to start a streak"
                return (g.met ? "Hit today" : "In progress") + "  ·  " + (g.label || "0m") + " of " + (g.target || "")
              }
              color: root.foreground
              opacity: 0.48
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              elide: Text.ElideRight
              width: parent.width
            }
          }

          NumberField {
            id: dailyField
            label: ""
            value: Number(root.goals.dailyMin) || 0
            from: 0
            to: 1440
            stepSize: 1
            fieldWidth: Style.space(76)
            foreground: root.foreground
            fontSize: Style.font.caption
            onModified: function(v) { if (overlay) overlay.setDailyGoal(v) }
          }
        }

        Meter {
          width: parent.width
          value: Number(root.goals.todayMs) || 0
          total: Number(root.goals.dailyMs) || 1
          foreground: root.foreground
          fill: Color.accent
        }
      }
    }

    Text {
      text: "PER APP"
      color: root.foreground
      opacity: 0.42
      font.family: Style.font.family
      font.pixelSize: Style.font.caption
      font.bold: true
      font.letterSpacing: 1.1
    }

    Row {
      width: parent.width
      spacing: Style.space(8)

      AppPicker {
        id: addPicker
        width: parent.width - addMin.implicitWidth - addBtn.implicitWidth - parent.spacing * 2
        foreground: root.foreground
        options: root.pickerOptions
        placeholderText: "Search or type an app…"
      }

      NumberField {
        id: addMin
        label: ""
        value: 60
        from: 1
        to: 1440
        stepSize: 1
        fieldWidth: Style.space(68)
        foreground: root.foreground
        fontSize: Style.font.caption
      }

      Button {
        id: addBtn
        text: "Add"
        fontSize: Style.font.caption
        foreground: root.foreground
        bordered: true
        anchors.verticalCenter: addPicker.verticalCenter
        enabled: String(addPicker.value || "").length > 0
        onClicked: root.addSelected()
      }
    }

    Repeater {
      model: root.appGoals

      Rectangle {
        required property var modelData
        width: column.width
        implicitHeight: appInner.implicitHeight + Style.space(14)
        radius: Style.cornerRadius
        color: Util.alpha(root.foreground, 0.045)

        Column {
          id: appInner
          anchors.left: parent.left
          anchors.right: parent.right
          anchors.verticalCenter: parent.verticalCenter
          anchors.margins: Style.space(10)
          spacing: Style.space(7)

          Item {
            width: parent.width
            implicitHeight: Math.max(appTitle.implicitHeight, removeBtn.implicitHeight, appField.implicitHeight)

            Column {
              id: appTitle
              anchors.left: parent.left
              anchors.right: appField.left
              anchors.rightMargin: Style.space(8)
              anchors.verticalCenter: parent.verticalCenter
              spacing: 1

              Text {
                text: String(modelData.name || modelData.id || "")
                color: root.foreground
                font.family: Style.font.family
                font.pixelSize: Style.font.bodySmall
                font.bold: true
                elide: Text.ElideRight
                width: parent.width
              }

              Text {
                text: (modelData.met ? "Hit" : "In progress")
                  + "  ·  streak " + (modelData.streak || 0)
                  + "  ·  " + (Number(modelData.weekHits) || 0) + "/7"
                  + (modelData.name && modelData.id && modelData.name !== modelData.id ? "  ·  " + modelData.id : "")
                color: modelData.met ? root.foreground : Color.urgent
                opacity: 0.55
                font.family: Style.font.family
                font.pixelSize: Style.font.caption
                elide: Text.ElideRight
                width: parent.width
              }
            }

            NumberField {
              id: appField
              anchors.right: removeBtn.left
              anchors.rightMargin: Style.space(4)
              anchors.verticalCenter: parent.verticalCenter
              label: ""
              value: Number(modelData.dailyMin) || 0
              from: 1
              to: 1440
              stepSize: 1
              fieldWidth: Style.space(64)
              foreground: root.foreground
              fontSize: Style.font.caption
              onModified: function(v) { if (overlay) overlay.setAppGoal(modelData.id, v) }
            }

            Button {
              id: removeBtn
              anchors.right: parent.right
              anchors.verticalCenter: parent.verticalCenter
              text: "Remove"
              fontSize: Style.font.caption
              foreground: root.foreground
              horizontalPadding: Style.space(8)
              verticalPadding: Style.space(3)
              tooltipText: "Delete this app goal"
              onClicked: if (overlay) overlay.deleteAppGoal(modelData.id)
            }
          }

          Item {
            width: parent.width
            implicitHeight: Style.space(12)

            Meter {
              anchors.left: parent.left
              anchors.right: usedLabel.left
              anchors.rightMargin: Style.space(8)
              anchors.verticalCenter: parent.verticalCenter
              value: Number(modelData.todayMs) || 0
              total: Number(modelData.dailyMin || 0) * 60000 || 1
              foreground: root.foreground
              fill: Color.accent
              danger: !modelData.met
            }

            Text {
              id: usedLabel
              anchors.right: parent.right
              anchors.verticalCenter: parent.verticalCenter
              text: (modelData.label || "0m") + " / " + (modelData.target || "")
              color: root.foreground
              opacity: 0.5
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
            }
          }
        }
      }
    }

    Text {
      visible: root.appGoals.length === 0
      width: parent.width
      text: "No per-app goals yet. Use the search above to add one."
      color: root.foreground
      opacity: 0.4
      wrapMode: Text.WordWrap
      font.family: Style.font.family
      font.pixelSize: Style.font.caption
    }
  }
}
