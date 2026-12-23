// The short background time iOS gives an app that asks for it when it leaves the screen (about 30
// seconds): the link to the computer stays up meanwhile, so the app still hears a permission or a
// finished agent and can post its notification (mobile/src/live). When the time is over, or the
// app comes back, the task is ended, as UIKit requires. No background mode is used.
import ExpoModulesCore
import UIKit

public class FaustianBackgroundModule: Module {
  private var task: UIBackgroundTaskIdentifier = .invalid

  public func definition() -> ModuleDefinition {
    Name("FaustianBackground")

    OnAppEntersBackground {
      DispatchQueue.main.async { self.begin() }
    }

    OnAppEntersForeground {
      DispatchQueue.main.async { self.end() }
    }

    // Called once by the app, so the module is made at start.
    Function("ready") { () -> Bool in true }
  }

  private func begin() {
    end()
    task = UIApplication.shared.beginBackgroundTask(withName: "faustian.link") { [weak self] in
      self?.end()
    }
  }

  private func end() {
    if task != .invalid {
      UIApplication.shared.endBackgroundTask(task)
      task = .invalid
    }
  }
}
