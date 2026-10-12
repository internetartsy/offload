// Everything the site says lives here; components only lay it out.

export const nav = [
  { label: "Download", href: "#download" },
  { label: "How it works", href: "#how" },
  { label: "Platforms", href: "#platforms" },
  { label: "Connect", href: "#connect" },
  { label: "FAQ", href: "#faq" },
];

export const transfer = {
  camera: "Osmo Pocket 4 Pro",
  steps: [
    { label: "Pair over Bluetooth", meta: "OsmoPocket4P" },
    { label: "Join camera Wi-Fi", meta: "192.168.2.1" },
    { label: "Read the card", meta: "10 files · 2 new" },
  ],
  files: [
    { name: "DJI_20261012013118_0093_D.MP4", format: "1080p 30fps Portrait", size: "76.5 MB", state: "Already here" },
    { name: "DJI_20261009234059_0087_D.MP4", format: "1080p 30fps Portrait", size: "710 MB", state: "Already here" },
    { name: "DJI_20261009200902_0085_D.MP4", format: "1080p 30fps Portrait", size: "resuming at 58 MB", state: "Copying", active: true },
  ],
};

export const problem =
  "Getting clips off a camera shouldn't take three apps. Usually it's the phone app, then a cloud folder, then a cable when the cloud gives up. Offload skips all of it and copies straight to your computer.";

export const ways = [
  {
    route: ["Camera", "Computer"],
    name: "Offload Desktop",
    points: [
      "No phone and no cable. The computer talks to the camera directly.",
      "Asks where to save before every transfer, with recent folders one click away.",
      "Copies only what's new; an interrupted file picks up where it stopped.",
      "Sorts clips into folders like 4K 60fps Landscape and 1080p 30fps Portrait.",
    ],
    when: "Your camera is next to the computer and is a supported Osmo model.",
  },
  {
    route: ["Camera", "Phone", "Computer"],
    name: "Offload Phone",
    points: [
      "iPhone and Android apps send clips to Offload Receiver on your computer.",
      "Scan the QR code on the computer once; the phone remembers it.",
      "Full quality, original format, resumes after a dropped connection.",
      "No app? Any phone browser can send from the receiver's page.",
    ],
    when: "The clips are already on your phone, or your camera isn't supported directly.",
  },
];

export const steps = [
  { title: "Pair", text: "Offload finds the camera over Bluetooth. The first time, tap ✓ on the camera's screen.", tech: "Bluetooth LE" },
  { title: "Join", text: "The camera hands over its Wi-Fi name and password. The computer joins the camera's own network.", tech: "192.168.2.1" },
  { title: "Read", text: "The camera lists its card: names, sizes, resolution and frame rate. Nothing is copied yet.", tech: "UDP 9004" },
  { title: "Copy", text: "New files download at full quality into the folder you picked. Files you already have are skipped.", tech: "HTTP, resumable" },
];

export const features = [
  { title: "Pick the folder, every time", text: "Before each transfer, choose where it goes. Your last-used and recent folders are right there.", art: "folders" },
  { title: "Sorted by quality", text: "Clips land in folders named for their resolution, frame rate and orientation, read from the camera before copying.", art: "sort" },
  { title: "Never copies twice", text: "A small record in the folder remembers what came over. Move the folder and it still knows.", art: "check" },
  { title: "Picks up where it stopped", text: "Wi-Fi drops mid-clip? The next connect resumes that file from the last byte.", art: "resume" },
  { title: "Stops before the disk fills", text: "Offload checks the free space before each file and stops cleanly, keeping everything copied so far.", art: "disk" },
  { title: "Show in Finder", text: "Jump to the folder or straight to one clip from the finished screen.", art: "reveal" },
];

export const platforms = {
  columns: ["macOS", "Windows 10 / 11", "Ubuntu"],
  rows: [
    {
      label: "Offload Desktop",
      sub: "camera → computer",
      cells: [
        { status: "yes", text: "Live-tested with an Osmo Pocket 4 Pro. Joins the camera's Wi-Fi automatically." },
        { status: "part", text: "Runs, untested with a camera. Joins the camera's Wi-Fi automatically with netsh." },
        { status: "part", text: "Runs, untested with a camera. Joins the camera's Wi-Fi automatically with NetworkManager." },
      ],
    },
    {
      label: "Offload Receiver",
      sub: "phone → computer",
      cells: [
        { status: "yes", text: "Native window with a pairing QR code." },
        { status: "yes", text: "Native window through WebView2, built into Windows 10 / 11." },
        { status: "yes", text: "Native window with GTK WebKit, or your browser." },
      ],
    },
    {
      label: "Bluetooth",
      sub: "Offload Desktop only",
      cells: [
        { text: "macOS asks once. Works in the packaged app." },
        { text: "Settings → Bluetooth & devices → on." },
        { text: "sudo apt install bluez" },
      ],
    },
  ],
  note: "“Runs, untested” means the code paths exist and the automated tests pass, but nobody has copied from a real camera on that system yet. Phones: iPhone app on iOS 16+, Android app on Android 8+.",
};

export const connect = [
  {
    id: "mac",
    label: "macOS",
    desktop: {
      title: "Camera → Mac",
      steps: [
        { text: "Build and open Offload. The build installs what it needs, runs the tests and makes Offload.app (needs Node.js: brew install node).", cmd: "cd offload/desktop && ./packaging/build.sh && open dist/Offload.app" },
        { text: "Allow Bluetooth and Local Network when macOS asks." },
        { text: "Close DJI Mimo on your phone, wake the camera, then Find my camera → Connect." },
        { text: "Choose where to save, and tap ✓ on the camera the first time." },
      ],
    },
    phone: {
      title: "Phone → Mac",
      steps: [
        { text: "Build and open the receiver.", cmd: 'cd offload/phone/receiver && ./packaging/build.sh && open "dist/Offload Receiver.app"' },
        { text: "Put the phone and the Mac on the same Wi-Fi, or on the phone's hotspot." },
        { text: "Scan the QR code with the Offload app, or open the link under it in the phone's browser." },
        { text: "Pick clips from Photos or Files. They land in ~/Movies/Offload." },
      ],
    },
  },
  {
    id: "windows",
    label: "Windows",
    desktop: {
      title: "Camera → Windows PC",
      steps: [
        { text: "Install Python 3.11+ (tick Add to PATH) and Node.js, then build in Command Prompt. It runs the tests, then makes Offload.exe and a zip to share.", cmd: "cd offload\\desktop && packaging\\build.bat" },
        { text: "Turn Bluetooth on in Settings → Bluetooth & devices." },
        { text: "Open Offload.", cmd: "dist\\Offload\\Offload.exe" },
        { text: "Find my camera → Connect. Offload joins the camera's Wi-Fi by itself; if Windows refuses, it shows the network and password to join from the taskbar." },
      ],
    },
    phone: {
      title: "Phone → Windows PC",
      steps: [
        { text: "Build the receiver.", cmd: "cd offload\\phone\\receiver && packaging\\build.bat" },
        { text: "Open it. If Windows Firewall asks, allow it on private networks so the phone can reach it.", cmd: "\"dist\\Offload Receiver\\Offload Receiver.exe\"" },
        { text: "Scan the QR code with the phone app, or open the link in the phone's browser." },
      ],
    },
  },
  {
    id: "ubuntu",
    label: "Ubuntu",
    desktop: {
      title: "Camera → Ubuntu",
      steps: [
        { text: "Install the system parts once (the last four give it a native window).", cmd: "sudo apt install -y python3 python3-venv bluez network-manager nodejs npm libgirepository-2.0-dev libcairo2-dev pkg-config gir1.2-webkit2-4.1" },
        { text: "Build Offload and add it to the Applications menu.", cmd: "cd offload/desktop && ./packaging/build.sh && sh packaging/linux-launcher.sh" },
        { text: "Open Offload from the Applications menu, or run it directly.", cmd: "./dist/Offload/Offload" },
        { text: "Find my camera → Connect. Offload joins the camera's Wi-Fi with nmcli." },
      ],
    },
    phone: {
      title: "Phone → Ubuntu",
      steps: [
        { text: "Build the receiver and add it to the Applications menu.", cmd: "cd offload/phone/receiver && ./packaging/build.sh && sh packaging/linux-launcher.sh" },
        { text: "Open it. If ufw is on, allow the port it shows (8787 by default).", cmd: "\"./dist/Offload Receiver/Offload Receiver\"" },
        { text: "Scan the QR code with the phone app, or open the link in the phone's browser." },
      ],
    },
  },
];

export const tree = [
  { depth: 0, name: "Offload/", dim: "~/Movies/" },
  { depth: 1, name: "4K 60fps Landscape/" },
  { depth: 2, name: "DJI_20260802195620_0122_D.MP4", file: true },
  { depth: 1, name: "1080p 30fps Portrait/" },
  { depth: 2, name: "DJI_20261012013118_0093_D.MP4", file: true },
  { depth: 2, name: "DJI_20261009234059_0087_D.MP4", file: true },
  { depth: 1, name: "Photos/" },
  { depth: 2, name: "DJI_20260903165023_0012_D.JPG", file: true },
];

export const cameras = {
  supported: ["Osmo Pocket 4 Pro", "Osmo Pocket 4", "Osmo Pocket 3", "Osmo Action 6", "Osmo Action 5 Pro", "Osmo Action 4", "Osmo Nano"],
  unsupported: ["Osmo 360"],
  note: "The camera protocol comes from the open-source Osmosis project, which tested these models on hardware. Osmo 360 pairs but never opens its Wi-Fi to third-party apps.",
};

export const faq = [
  { q: "Does anything go to the cloud?", a: "No. The camera, phone and computer talk to each other over Wi-Fi. Nothing leaves your network." },
  { q: "Can it delete clips on my camera?", a: "No. Offload only reads from the camera. Clean up the card on the camera itself." },
  { q: "Why does my Mac lose internet while copying?", a: "It's connected to the camera's Wi-Fi, which has no internet. Your usual network comes back when the camera's Wi-Fi turns off." },
  { q: "Does it know which clips are D-Log?", a: "Not yet. The camera's file list doesn't say which colour profile a clip used, so Offload sorts by resolution, frame rate and orientation." },
  { q: "What if my disk is nearly full?", a: "Offload checks before each file and stops cleanly, keeping everything already copied. Free some space or pick another drive, then connect again." },
  { q: "Do I need DJI Mimo?", a: "Only once, to activate a new camera. Close it before connecting: a camera talks to one app at a time." },
];

export const footer = {
  columns: [
    { title: "Product", links: [{ label: "How it works", href: "#how" }, { label: "Platforms", href: "#platforms" }, { label: "Connect", href: "#connect" }] },
    { title: "Versions", links: [{ label: "Offload Desktop", href: "#ways" }, { label: "Offload Phone", href: "#ways" }, { label: "Cameras", href: "#cameras" }] },
    { title: "Help", links: [{ label: "FAQ", href: "#faq" }, { label: "Where files go", href: "#files" }] },
  ],
  legal: "DJI, Osmo and Mimo are trademarks of SZ DJI Technology. Offload is not affiliated with DJI. MIT licence; camera protocol from the open-source Osmosis project (MIT).",
};

// Installers come from the GitHub Actions release (push a tag like v1.0.0).
// Set `base` to "https://github.com/<owner>/<repo>/releases/latest/download"
// once the repository exists; until then the buttons say they're coming.
export const downloads = {
  base: null,
  version: "1.0.0",
  systems: [
    {
      id: "mac",
      name: "macOS",
      req: "macOS 11 or later · Apple silicon (M1 and newer)",
      how: "Open the .dmg and drag the app into Applications.",
      files: [
        { app: "Offload", file: "Offload.dmg", note: "Camera → Mac" },
        { app: "Offload Receiver", file: "Offload-Receiver.dmg", note: "Phone → Mac" },
      ],
    },
    {
      id: "windows",
      name: "Windows",
      req: "Windows 10 or 11 · 64-bit",
      how: "Run the setup and follow the wizard. It adds Start-menu and desktop shortcuts and an uninstaller.",
      files: [
        { app: "Offload", file: "Offload-Setup.exe", note: "Camera → PC" },
        { app: "Offload Receiver", file: "Offload-Receiver-Setup.exe", note: "Phone → PC" },
      ],
    },
    {
      id: "ubuntu",
      name: "Ubuntu",
      req: "Ubuntu 22.04 or later · 64-bit",
      how: "Double-click the .deb to install it in the App Center, or: sudo apt install ./offload_1.0.0_amd64.deb",
      files: [
        { app: "Offload", file: "offload_1.0.0_amd64.deb", note: "Camera → PC" },
        { app: "Offload Receiver", file: "offload-receiver_1.0.0_amd64.deb", note: "Phone → PC" },
      ],
    },
  ],
};
