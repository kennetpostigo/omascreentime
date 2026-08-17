import QtQuick
import Quickshell
import Quickshell.Io

// Keep the Rust tracker alive even when the bar chip is hidden.
// All focus accounting lives in omascreentime-track; this only supervises it.
Item {
  id: root

  property var shell: null

  function trackerPath() {
    var url = String(Qt.resolvedUrl("../target/release/omascreentime-track"))
    return url.replace(/^file:\/\//, "")
  }

  function ensure() {
    if (ensureProc.running) return
    ensureProc.command = [trackerPath(), "ensure"]
    ensureProc.running = true
  }

  Component.onCompleted: ensure()

  Timer {
    interval: 60000
    running: true
    repeat: true
    onTriggered: root.ensure()
  }

  Process {
    id: ensureProc
  }
}
