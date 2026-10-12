import AVFoundation
import OsmoRelayUploader
import SwiftUI

enum ConnectionLinkParser {
    static func parse(_ text: String) -> ConnectionLink? { ConnectionLink(string: text) }
}

/// First run: point the phone at the QR code on the computer, or paste its link.
struct ConnectView: View {
    @EnvironmentObject private var connection: ConnectionStore
    @State private var scanning = false
    @State private var pasted = ""
    @State private var error: String?

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 28) {
                    VStack(spacing: 12) {
                        Image(systemName: "video")
                            .font(.system(size: 30, weight: .regular))
                            .frame(width: 68, height: 68)
                            .background(.background, in: RoundedRectangle(cornerRadius: 18))
                            .overlay(RoundedRectangle(cornerRadius: 18).stroke(.quaternary))
                        Text("Connect to your computer")
                            .font(.title2.weight(.semibold))
                        Text("Open OsmoRelay on your computer, choose Phone upload, and scan the QR code it shows.")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                            .multilineTextAlignment(.center)
                    }
                    .padding(.top, 24)

                    Button {
                        scanning = true
                    } label: {
                        Label("Scan QR code", systemImage: "qrcode.viewfinder")
                            .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(.borderedProminent)
                    .controlSize(.large)

                    VStack(alignment: .leading, spacing: 8) {
                        Text("Or paste the link")
                            .font(.footnote.weight(.medium))
                            .foregroundStyle(.secondary)
                        HStack {
                            TextField("http://192.168.1.5:8787/send?token=…", text: $pasted)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                                .keyboardType(.URL)
                                .font(.callout.monospaced())
                                .submitLabel(.go)
                                .onSubmit(connectPasted)
                            Button("Connect", action: connectPasted)
                                .disabled(pasted.trimmingCharacters(in: .whitespaces).isEmpty)
                        }
                        .padding(12)
                        .background(.background, in: RoundedRectangle(cornerRadius: 12))
                        .overlay(RoundedRectangle(cornerRadius: 12).stroke(.quaternary))
                    }

                    if let error {
                        Text(error)
                            .font(.footnote)
                            .foregroundStyle(.red)
                            .multilineTextAlignment(.center)
                    }

                    Text("Your phone and computer need to be on the same Wi-Fi.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
                .padding(.horizontal, 24)
            }
            .background(Color(.systemGroupedBackground))
            .sheet(isPresented: $scanning) {
                ScannerSheet { code in
                    scanning = false
                    accept(code)
                }
            }
        }
    }

    private func connectPasted() {
        accept(pasted)
    }

    private func accept(_ text: String) {
        if let link = ConnectionLinkParser.parse(text) {
            error = nil
            connection.save(link)
        } else {
            error = "That isn't an OsmoRelay link. It should look like http://…:8787/send?token=…"
        }
    }
}

struct ScannerSheet: View {
    let onCode: (String) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var denied = AVCaptureDevice.authorizationStatus(for: .video) == .denied

    var body: some View {
        NavigationStack {
            ZStack {
                if denied {
                    ContentUnavailableNote(
                        title: "Camera access is off",
                        message: "Allow camera access for OsmoRelay in Settings, or paste the link instead."
                    )
                } else {
                    QRScannerView(onCode: onCode, onDenied: { denied = true })
                        .ignoresSafeArea()
                    RoundedRectangle(cornerRadius: 24)
                        .stroke(.white.opacity(0.9), lineWidth: 3)
                        .frame(width: 240, height: 240)
                }
            }
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
            }
            .navigationTitle("Scan the QR code")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

struct ContentUnavailableNote: View {
    let title: String
    let message: String

    var body: some View {
        VStack(spacing: 8) {
            Text(title).font(.headline)
            Text(message).font(.subheadline).foregroundStyle(.secondary).multilineTextAlignment(.center)
        }
        .padding(32)
    }
}

/// AVFoundation QR reader. Reports the first code once.
struct QRScannerView: UIViewControllerRepresentable {
    let onCode: (String) -> Void
    let onDenied: () -> Void

    func makeUIViewController(context: Context) -> ScannerController {
        let controller = ScannerController()
        controller.onCode = onCode
        controller.onDenied = onDenied
        return controller
    }

    func updateUIViewController(_ controller: ScannerController, context: Context) {}
}

final class ScannerController: UIViewController, AVCaptureMetadataOutputObjectsDelegate {
    var onCode: ((String) -> Void)?
    var onDenied: (() -> Void)?
    private let session = AVCaptureSession()
    private var reported = false

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        AVCaptureDevice.requestAccess(for: .video) { granted in
            DispatchQueue.main.async {
                granted ? self.configure() : self.onDenied?()
            }
        }
    }

    private func configure() {
        guard
            let device = AVCaptureDevice.default(for: .video),
            let input = try? AVCaptureDeviceInput(device: device),
            session.canAddInput(input)
        else { return }  // no camera (e.g. the simulator): the paste field still works
        session.addInput(input)
        let output = AVCaptureMetadataOutput()
        guard session.canAddOutput(output) else { return }
        session.addOutput(output)
        output.setMetadataObjectsDelegate(self, queue: .main)
        output.metadataObjectTypes = [.qr]
        let preview = AVCaptureVideoPreviewLayer(session: session)
        preview.videoGravity = .resizeAspectFill
        preview.frame = view.bounds
        view.layer.addSublayer(preview)
        DispatchQueue.global(qos: .userInitiated).async { self.session.startRunning() }
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        view.layer.sublayers?.first { $0 is AVCaptureVideoPreviewLayer }?.frame = view.bounds
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        if session.isRunning { session.stopRunning() }
    }

    func metadataOutput(_ output: AVCaptureMetadataOutput, didOutput objects: [AVMetadataObject], from connection: AVCaptureConnection) {
        guard !reported, let code = (objects.first as? AVMetadataMachineReadableCodeObject)?.stringValue else { return }
        reported = true
        UINotificationFeedbackGenerator().notificationOccurred(.success)
        onCode?(code)
    }
}
