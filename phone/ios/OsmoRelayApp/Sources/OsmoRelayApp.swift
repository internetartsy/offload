import SwiftUI

@main
struct OsmoRelayApp: App {
    @StateObject private var connection = ConnectionStore()
    @StateObject private var queue = UploadQueue()

    init() {
        Staging.clear()
    }

    var body: some Scene {
        WindowGroup {
            Group {
                if let link = connection.link {
                    UploadView(link: link)
                } else {
                    ConnectView()
                }
            }
            .environmentObject(connection)
            .environmentObject(queue)
            .onAppear { queue.configure(connection.link) }
            .onChange(of: connection.link) { queue.configure($0) }
        }
    }
}
