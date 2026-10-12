import OsmoRelayUploader
import PhotosUI
import SwiftUI
import UniformTypeIdentifiers

/// Pick clips from Photos or Files and watch them go.
struct UploadView: View {
    let link: ConnectionLink
    @EnvironmentObject private var connection: ConnectionStore
    @EnvironmentObject private var queue: UploadQueue
    @State private var photoSelection: [PhotosPickerItem] = []
    @State private var importingFiles = false
    @State private var confirmForget = false

    var body: some View {
        NavigationStack {
            List {
                Section {
                    HStack(spacing: 12) {
                        Image(systemName: "desktopcomputer")
                            .frame(width: 36, height: 36)
                            .background(Color(.secondarySystemFill), in: RoundedRectangle(cornerRadius: 9))
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Sending to").font(.caption).foregroundStyle(.secondary)
                            Text(link.displayHost).font(.callout.monospaced())
                        }
                        Spacer()
                        if link.fingerprint != nil {
                            Label("Pinned", systemImage: "lock.fill").font(.caption).labelStyle(.titleAndIcon)
                                .foregroundStyle(.secondary)
                        }
                    }
                }

                Section {
                    PhotosPicker(selection: $photoSelection, matching: .any(of: [.videos, .images]),
                                 preferredItemEncoding: .current) {
                        Label("Choose from Photos", systemImage: "photo.on.rectangle")
                    }
                    Button {
                        importingFiles = true
                    } label: {
                        Label("Choose from Files", systemImage: "folder")
                    }
                } footer: {
                    Text("Clips are sent at full quality, in the original format.")
                }

                if !queue.items.isEmpty {
                    Section {
                        ForEach(queue.items) { item in
                            UploadRow(item: item)
                        }
                    } header: {
                        HStack {
                            Text(queue.isRunning ? "Sending \(queue.pendingCount) left" : "\(queue.sentCount) sent")
                            Spacer()
                            if queue.items.contains(where: { if case .failed = $0.status { return true } else { return false } }) {
                                Button("Retry") { queue.retryFailed() }.font(.footnote)
                            }
                            if !queue.isRunning, queue.items.contains(where: \.isFinished) {
                                Button("Clear") { queue.clearFinished() }.font(.footnote)
                            }
                        }
                    }
                }
            }
            .navigationTitle("OsmoRelay")
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Menu {
                        if queue.isRunning {
                            Button("Stop sending", role: .destructive) { queue.cancelAll() }
                        }
                        Button("Connect to another computer", role: .destructive) { confirmForget = true }
                    } label: {
                        Image(systemName: "ellipsis.circle")
                    }
                }
            }
            .confirmationDialog("Forget this computer?", isPresented: $confirmForget, titleVisibility: .visible) {
                Button("Forget and scan again", role: .destructive) {
                    queue.cancelAll()
                    connection.forget()
                }
            } message: {
                Text("You'll need to scan its QR code again.")
            }
            .onChange(of: photoSelection) { picked in
                guard !picked.isEmpty else { return }
                photoSelection = []
                for item in picked { stage(item) }
            }
            .fileImporter(isPresented: $importingFiles, allowedContentTypes: [.movie, .image, .audio, .item],
                          allowsMultipleSelection: true) { result in
                if case .success(let urls) = result { urls.forEach(stageFile) }
            }
        }
    }

    /// Photos hands over a temporary file; copy it to the outbox before it vanishes.
    private func stage(_ item: PhotosPickerItem) {
        let placeholder = queue.addPreparing(name: "Preparing…")
        let key = item.itemIdentifier ?? UUID().uuidString
        Task {
            do {
                let picked: PickedFile?
                if item.supportedContentTypes.contains(where: { $0.conforms(to: .movie) }) {
                    picked = try await item.loadTransferable(type: PickedMovie.self).map(\.file)
                } else {
                    picked = try await item.loadTransferable(type: PickedImage.self).map(\.file)
                }
                guard let picked else { throw CocoaError(.fileReadUnknown) }
                queue.ready(placeholder, file: picked.url, name: picked.url.lastPathComponent,
                            stableKey: key, ownsFile: true)
            } catch {
                queue.failPreparing(placeholder, "Couldn't read this item from Photos.")
            }
        }
    }

    /// Files from the Files app are copied too: the security-scoped grant ends
    /// when the picker closes, and a resume may happen much later.
    private func stageFile(_ url: URL) {
        let placeholder = queue.addPreparing(name: url.lastPathComponent)
        Task.detached(priority: .userInitiated) {
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
            do {
                let dest = Staging.newURL(for: url.lastPathComponent)
                try FileManager.default.createDirectory(at: dest.deletingLastPathComponent(),
                                                        withIntermediateDirectories: true)
                try FileManager.default.copyItem(at: url, to: dest)
                let modified = (try? url.resourceValues(forKeys: [.contentModificationDateKey]))?
                    .contentModificationDate?.timeIntervalSince1970 ?? 0
                await queue.ready(placeholder, file: dest, name: url.lastPathComponent,
                                  stableKey: "\(url.lastPathComponent):\(Int(modified))", ownsFile: true)
            } catch {
                await queue.failPreparing(placeholder, "Couldn't copy this file (\(error.localizedDescription)).")
            }
        }
    }
}

struct UploadRow: View {
    let item: UploadItem

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 10) {
                icon
                VStack(alignment: .leading, spacing: 2) {
                    Text(item.name).font(.callout).lineLimit(1).truncationMode(.middle)
                    Text(detail).font(.caption).foregroundStyle(detailColor).lineLimit(2)
                }
                Spacer(minLength: 0)
            }
            if item.status == .sending {
                ProgressView(value: item.progress)
            }
        }
        .padding(.vertical, 2)
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder private var icon: some View {
        switch item.status {
        case .done: Image(systemName: "checkmark.circle.fill").foregroundStyle(.green)
        case .failed: Image(systemName: "exclamationmark.circle.fill").foregroundStyle(.red)
        case .sending: ProgressView().controlSize(.small)
        case .preparing: ProgressView().controlSize(.small)
        case .queued: Image(systemName: "clock").foregroundStyle(.secondary)
        }
    }

    private var detail: String {
        let size = ByteCountFormatter.string(fromByteCount: Int64(item.size), countStyle: .file)
        switch item.status {
        case .preparing: return "Preparing…"
        case .queued: return "Waiting · \(size)"
        case .sending: return "\(Int(item.progress * 100))% of \(size)"
        case .done(let savedAs): return savedAs == item.name ? "Sent · \(size)" : "Sent as \(savedAs)"
        case .failed(let why): return why
        }
    }

    private var detailColor: Color {
        if case .failed = item.status { return .red }
        return .secondary
    }
}

// MARK: - Photos transfer

struct PickedFile {
    let url: URL
}

private func receive(_ received: ReceivedTransferredFile) throws -> PickedFile {
    let dest = Staging.newURL(for: received.file.lastPathComponent)
    try FileManager.default.createDirectory(at: dest.deletingLastPathComponent(), withIntermediateDirectories: true)
    try FileManager.default.copyItem(at: received.file, to: dest)
    return PickedFile(url: dest)
}

struct PickedMovie: Transferable {
    let file: PickedFile
    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(contentType: .movie) { SentTransferredFile($0.file.url) } importing: {
            PickedMovie(file: try receive($0))
        }
    }
}

struct PickedImage: Transferable {
    let file: PickedFile
    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(contentType: .image) { SentTransferredFile($0.file.url) } importing: {
            PickedImage(file: try receive($0))
        }
    }
}
