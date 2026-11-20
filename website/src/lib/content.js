// Everything the site says lives here; components only lay it out.

export const nav = [
  { label: "Download", href: "#download" },
  { label: "How it works", href: "#how" },
  { label: "Pricing", href: "#pricing" },
  { label: "Platforms", href: "#platforms" },
  { label: "Connect", href: "#connect" },
  { label: "FAQ", href: "#faq" },
];

// The hook: who it's for, the job it does, and proof it does it.
export const hero = {
  tag: "For action cameras · Mac · iPad · Android tablets · Windows and Ubuntu soon",
  lead: "Your clips, off any action camera and onto your computer.",
  leadEnd: "No cable, no phone, no cloud.",
  sub: "Pairs over Bluetooth, copies over Wi-Fi at full quality, sorts by resolution as it lands. Mac, iPad and Android tablets today. DJI today, GoPro next, every other camera through your phone.",
};

// Measured on a live Osmo Pocket 4 Pro → MacBook (2026-10-13).
export const proof = [
  { value: "37 MB/s", label: "full-quality copy over the camera's own Wi-Fi" },
  { value: "15 s", label: "to list 112 clips from the card" },
  { value: "Once", label: "you approve the computer on the camera, then it just connects" },
  { value: "4 MB", label: "native app for Mac, iPad, Android tablets — Windows and Ubuntu on the way" },
];

export const audience = {
  eyebrow: "Who it's for",
  title: "Shoot on an action camera, edit on a laptop",
  lead: "If the end of a shoot means the phone app, a cloud folder and finally a cable, Offload is for you.",
  people: [
    { who: "Vloggers and YouTubers", why: "Today's clips on the editing machine before the coffee's done." },
    { who: "Travel and outdoor shooters", why: "Empty the card at the hotel, with no cable in the bag and no signal needed." },
    { who: "Small production crews", why: "Every camera's footage straight to the edit drive, sorted by resolution." },
  ],
};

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
  "Finish shooting, start editing. The camera's own app backs up to your phone; Offload goes straight to your editing machine, with no phone app, cloud folder or cable in between.";

export const ways = [
  {
    route: ["Camera", "Computer"],
    name: "From the camera",
    points: [
      "No phone and no cable. The computer talks to the camera directly.",
      "Asks where to save before every transfer, with recent folders one click away.",
      "Copies only what's new; an interrupted file picks up where it stopped.",
      "Sorts clips into folders like 4K 60fps Landscape and 1080p 30fps Portrait.",
    ],
    when: "Your camera is next to the computer and is a supported model.",
  },
  {
    route: ["Camera", "Phone", "Computer"],
    name: "From your phone · coming soon",
    points: [
      "The iPhone and Android apps send to a receiver on your computer.",
      "Scan its QR code with the phone once; it remembers the computer.",
      "Full quality, original format, resumes after a dropped connection.",
      "Not inside the Offload app yet: for now the receiver runs on its own (see Connect).",
    ],
    when: "The clips are already on your phone, or your camera isn't supported directly.",
  },
];

export const steps = [
  { title: "Pair", text: "Offload finds the camera over Bluetooth. The first time, tap ✓ on the camera's screen.", tech: "Bluetooth LE" },
  { title: "Join", text: "The camera hands over its Wi-Fi name and password. The computer joins the camera's own network.", tech: "192.168.2.1" },
  { title: "Choose", text: "The camera lists its card and Offload shows what fits on your computer. Tick the clips you want; nothing is copied yet.", tech: "UDP 9004" },
  { title: "Copy", text: "Chosen clips download at full quality into the folder you picked. Pause, stop or resume any time; files you already have are skipped.", tech: "HTTP, resumable" },
];

export const features = [
  { title: "Pick the folder, every time", text: "Before each transfer, choose where it goes. Your last-used and recent folders are right there.", art: "folders" },
  { title: "Sorted by quality", text: "Clips land in folders named for their resolution, frame rate and orientation, like 4K 60fps Landscape. Slow-motion clips get their own.", art: "sort" },
  { title: "Never copies twice", text: "A small record in the folder remembers what came over. Move the folder and it still knows.", art: "check" },
  { title: "Pause, stop, resume", text: "Pause the whole copy or stop one clip, and carry on from the last byte. Wi-Fi drops mid-clip? It resumes by itself.", art: "resume" },
  { title: "Stops before the disk fills", text: "Offload checks the free space before each file and stops cleanly, keeping everything copied so far.", art: "disk" },
  { title: "Show the files", text: "Jump to the folder or straight to one clip in Finder, File Explorer or Files from the finished screen.", art: "reveal" },
];

export const platforms = {
  columns: ["macOS", "iPad", "Android tablets", "Windows 10 / 11", "Ubuntu"],
  rows: [
    {
      label: "Offload",
      sub: "camera → device",
      cells: [
        { status: "yes", text: "Live-tested with an Osmo Pocket 4 Pro. Joins the camera's Wi-Fi automatically." },
        { status: "yes", text: "Native iPadOS app. Connects over Bluetooth and copies over the camera's Wi-Fi." },
        { status: "yes", text: "Native Android app for tablets. Connects over Bluetooth and copies over the camera's Wi-Fi." },
        { status: "soon", text: "Built and running, being tested with cameras. Joins the camera's Wi-Fi automatically with netsh." },
        { status: "soon", text: "Built and running, being tested with cameras. Joins the camera's Wi-Fi automatically with NetworkManager." },
      ],
    },
    {
      label: "Receive from phone",
      sub: "separate receiver for now",
      cells: [
        { status: "part", text: "Run the phone receiver; it shows a pairing QR code." },
        { status: "part", text: "Receive clips from an iPhone or Android phone on the same Wi-Fi." },
        { status: "part", text: "Receive clips from a phone on the same Wi-Fi." },
        { status: "part", text: "Same receiver. Windows Firewall asks once; allow private networks." },
        { status: "part", text: "Same receiver. If ufw is on, allow the port it shows (8787)." },
      ],
    },
    {
      label: "Bluetooth",
      sub: "camera only",
      cells: [
        { text: "macOS asks once. Works in the packaged app." },
        { text: "iPadOS asks once. Allow in Settings → Offload → Bluetooth." },
        { text: "Allow in Settings → Apps → Offload → Permissions → Nearby devices." },
        { text: "Settings → Bluetooth & devices → on." },
        { text: "sudo apt install bluez" },
      ],
    },
  ],
  note: "Mac, iPad and Android tablets are live today. Windows 10 / 11 and Ubuntu 22.04+ are coming: the same app goes out once it has copied from a real camera on each system. Receiving from a phone moves into the Offload app in a later update; until then the receiver runs on its own. Phones: iPhone app on iOS 16+, Android app on Android 8+, or any phone browser.",
};

export const connect = [
  {
    id: "mac",
    label: "macOS",
    desktop: {
      title: "Camera → Mac",
      steps: [
        { text: "Get the download link by email (Download, below), open Offload.dmg and drag Offload into Applications." },
        { text: "Open Offload. Allow Bluetooth and Local Network when macOS asks." },
        { text: "Close DJI Mimo on your phone, wake the camera, then Find my camera → Connect." },
        { text: "Choose where to save, tap ✓ on the camera the first time, then pick the clips to copy." },
      ],
    },
    phone: {
      title: "Phone → Mac",
      steps: [
        { text: "Receiving from a phone is coming to the Offload app. Until then it runs as a separate receiver." },
        { text: "Put the phone and the Mac on the same Wi-Fi, or on the phone's hotspot." },
        { text: "Scan the receiver's QR code with the Offload phone app, or open its link in the phone's browser." },
        { text: "Pick clips from Photos or Files. They land in ~/Movies/Offload." },
      ],
    },
  },
  {
    id: "ipad",
    label: "iPad",
    desktop: {
      title: "Camera → iPad",
      steps: [
        { text: "Get Offload from the App Store on your iPad." },
        { text: "Open Offload. Allow Bluetooth and Local Network when iPadOS asks." },
        { text: "Close DJI Mimo on your phone, wake the camera, then Find my camera → Connect." },
        { text: "Choose where to save in the Files app, then pick the clips to copy." },
      ],
    },
    phone: {
      title: "Phone → iPad",
      steps: [
        { text: "Receiving from a phone is coming to the Offload app. Until then use the built-in receiver." },
        { text: "Put the phone and the iPad on the same Wi-Fi, or on the phone's hotspot." },
        { text: "Scan the receiver's QR code with the Offload phone app." },
        { text: "Pick clips from Photos or Files. They land in Offload's folder in Files." },
      ],
    },
  },
  {
    id: "android-tablet",
    label: "Android tablet",
    desktop: {
      title: "Camera → Android tablet",
      steps: [
        { text: "Get Offload from Google Play on your Android tablet." },
        { text: "Open Offload. Allow Nearby devices and Location when Android asks." },
        { text: "Close DJI Mimo on your phone, wake the camera, then Find my camera → Connect." },
        { text: "Choose where to save, then pick the clips to copy." },
      ],
    },
    phone: {
      title: "Phone → Android tablet",
      steps: [
        { text: "Receiving from a phone is coming to the Offload app. Until then use the built-in receiver." },
        { text: "Put the phone and the tablet on the same Wi-Fi." },
        { text: "Scan the receiver's QR code with the Offload phone app." },
        { text: "Pick clips from your gallery or file manager." },
      ],
    },
  },
  {
    id: "windows",
    label: "Windows · soon",
    desktop: {
      title: "Camera → Windows PC",
      steps: [
        { text: "Get the download link by email (Download, below) and run Offload-Setup.exe." },
        { text: "Turn Bluetooth on in Settings → Bluetooth & devices, then open Offload from the Start menu." },
        { text: "Find my camera → Connect. Offload joins the camera's Wi-Fi by itself; if Windows refuses, it shows the network and password to join from the taskbar." },
        { text: "Choose where to save, then pick the clips to copy." },
      ],
    },
    phone: {
      title: "Phone → Windows PC",
      steps: [
        { text: "Receiving from a phone is coming to the Offload app. Until then it runs as a separate receiver." },
        { text: "If Windows Firewall asks, allow it on private networks so the phone can reach it." },
        { text: "Scan the receiver's QR code with the phone app, or open its link in the phone's browser." },
      ],
    },
  },
  {
    id: "ubuntu",
    label: "Ubuntu · soon",
    desktop: {
      title: "Camera → Ubuntu",
      steps: [
        { text: "Get the download link by email (Download, below). Double-click offload_amd64.deb to install it, or run Offload.AppImage." },
        { text: "Make sure Bluetooth is on (Settings → Bluetooth), then open Offload from the Applications menu." },
        { text: "Find my camera → Connect. Offload joins the camera's Wi-Fi with NetworkManager." },
        { text: "Choose where to save, then pick the clips to copy." },
      ],
    },
    phone: {
      title: "Phone → Ubuntu",
      steps: [
        { text: "Receiving from a phone is coming to the Offload app. Until then it runs as a separate receiver." },
        { text: "If ufw is on, allow the port the receiver shows (8787 by default)." },
        { text: "Scan the receiver's QR code with the phone app, or open its link in the phone's browser." },
      ],
    },
  },
];

// Copying is the same on every plan; paid plans add cloud backup once a
// transfer is done (NAS, Nextcloud/WebDAV, S3-compatible today; Google Drive
// next, so it is marked soon). Checkout isn't live yet: the buttons go to
// Download and the note says when plans go on sale.
export const pricing = {
  plans: [
    {
      name: "Free trial", price: "$0", period: "first month", per: "Copies to your computer", cta: "Start free",
      extras: [{ text: "Cloud backup", off: true }],
    },
    {
      name: "3 months", price: "$9", period: "for 3 months", per: "$3 a month", cta: "Choose 3 months",
      extras: [{ text: "Cloud backup to your NAS, Nextcloud or S3" }, { text: "Google Drive", soon: true }],
    },
    {
      name: "1 year", price: "$29", period: "for 12 months", per: "$2.42 a month, the lowest rate", cta: "Choose 1 year", best: true,
      extras: [{ text: "Cloud backup to your NAS, Nextcloud or S3" }, { text: "Google Drive", soon: true }],
    },
  ],
  cloud: {
    title: "Cloud backup, once the transfer is done",
    text: "On a paid plan, Offload sends each finished copy on to your own storage: a NAS or any folder, Nextcloud or another WebDAV server, or S3, R2 and MinIO. It goes only after the clip is safely on your computer, each clip is saved once even if you rename it, and copying itself never waits on the internet.",
  },
  includesTitle: "In every plan",
  includes: [
    "Straight from the camera over its own Wi-Fi",
    "Pick files before copying, pause and resume",
    "Sorted by resolution, slow motion kept apart",
    "Mac, iPad and Android tablets today — Windows and Ubuntu when they launch",
  ],
  note: "",
};

export const cameras = {
  groups: [
    {
      title: "Straight from the camera",
      tag: "Supported",
      tone: "yes",
      how: "Bluetooth pairing, then the camera's own Wi-Fi. No phone needed.",
      models: [
        "Osmo Pocket 4 Pro",
        "Osmo Pocket 4",
        "Osmo Pocket 3",
        "Osmo Action 6",
        "Osmo Action 5 Pro",
        "Osmo Action 4",
        "Osmo Action 3",
        "Osmo Action 2",
        "Osmo Action",
        "Osmo Nano",
      ],
    },
    {
      title: "HoverAir",
      tag: "Flying Camera",
      tone: "ready",
      how: "Pocket flying cameras by ZeroZero Robotics: Versa (with attachable wings) and X1 series copy full-resolution flight clips over Wi-Fi.",
      models: ["HoverAir Versa", "HoverAir X1 ProMax", "HoverAir X1 Pro", "HoverAir X1"],
    },
    {
      title: "FeiyuTech",
      tag: "Modular Pocket",
      tone: "ready",
      how: "Feiyu Pocket 3 with detachable gimbal camera head and Pocket 2S import clips directly over high-speed Wi-Fi.",
      models: ["Feiyu Pocket 3", "Feiyu Pocket 2S", "Feiyu Pocket 2"],
    },
    {
      title: "GoPro",
      tag: "Coming soon",
      tone: "soon",
      how: "Built on GoPro's published Open GoPro interface; arriving in a coming update.",
      models: ["HERO13 Black", "HERO12 Black", "HERO11 Black", "HERO10 Black", "HERO9 Black", "GoPro HERO", "GoPro MAX"],
    },
    {
      title: "Through your phone",
      tag: "Any camera",
      tone: "phone",
      how: "Save clips to your phone with the camera's own app, then send them to your computer with Offload's phone route.",
      models: ["Insta360 X5", "Insta360 X4", "Insta360 X3", "Insta360 Ace Pro 2", "Insta360 Ace Pro", "Insta360 GO 3S", "Insta360 GO 3", "AgfaPhoto Realishot", "AgfaPhoto Action Cam 4K", "Osmo 360", "Akaso", "SJCAM", "Sony"],
    },
  ],
  note: "Insta360 and Osmo 360 don't open their Wi-Fi to other apps, so they go through the phone.",
};

export const finalCta = {
  title: "Finish shooting, start editing.",
  text: "Two minutes of setup, then it's Find my camera → Connect every time.",
};

export const faq = [
  { q: "Does anything go to the cloud?", a: "Not unless you ask. Copying runs between the camera and your computer over Wi-Fi. On a paid plan you can switch on cloud backup to your own storage (a NAS, Nextcloud or S3), which uploads each clip only after it is safely on your computer." },
  { q: "Can it delete clips on my camera?", a: "No. Offload only reads from the camera. Clean up the card on the camera itself." },
  { q: "Why does my Mac lose internet while copying?", a: "It's connected to the camera's Wi-Fi, which has no internet. Your usual network comes back when the camera's Wi-Fi turns off." },
  { q: "Does it know which clips are D-Log?", a: "Not yet. The camera's file list doesn't say which colour profile a clip used, so Offload sorts by resolution, frame rate and orientation." },
  { q: "What if my disk is nearly full?", a: "Offload checks before each file and stops cleanly, keeping everything already copied. Free some space or pick another drive, then connect again." },
  { q: "Do I need DJI Mimo?", a: "Only once, to activate a new camera. Close it before connecting: a camera talks to one app at a time." },
];

export const compliance = {
  eyebrow: "Trust & Safety",
  title: "Privacy & Compliance by Design",
  lead: "Offload is engineered for strict privacy, local data ownership, and zero tracking.",
  pillars: [
    {
      title: "100% Local-First",
      text: "Footage transfers directly from camera to computer over private peer-to-peer Wi-Fi. Files never touch any intermediary servers or third-party clouds.",
    },
    {
      title: "Zero Telemetry",
      text: "No tracking cookies, no Google Analytics, no advertising SDKs, and no telemetry pings. The desktop app and website respect your privacy.",
    },
    {
      title: "GDPR & CCPA Compliant",
      text: "We collect only your email address when you explicitly request an installer download link. Records expire automatically within 24 hours.",
    },
    {
      title: "Cryptographic Integrity",
      text: "In-app updates are cryptographically signed with Minisign Ed25519 signatures. The updater verifies each release before extraction to prevent tampering.",
    },
  ],
  trademarks: "DJI, Osmo, Mimo, GoPro, Insta360, HoverAir, FeiyuTech, and AgfaPhoto are trademarks of their respective owners. Offload is an independent product and is not affiliated with or endorsed by these companies.",
};

export const footer = {
  columns: [
    { title: "Product", links: [{ label: "How it works", href: "#how" }, { label: "Platforms", href: "#platforms" }, { label: "Connect", href: "#connect" }] },
    { title: "Ways in", links: [{ label: "From the camera", href: "#ways" }, { label: "From your phone (soon)", href: "#ways" }, { label: "Cameras", href: "#cameras" }] },
    { title: "Trust & Safety", links: [{ label: "Privacy & Compliance", href: "#compliance" }, { label: "Local-First Architecture", href: "#how" }, { label: "Security & Auditing", href: "#faq" }] },
    { title: "Help", links: [{ label: "FAQ", href: "#faq" }, { label: "Where files go", href: "#files" }] },
  ],
  legal: "© 2026 Offload. All rights reserved. DJI, Osmo, GoPro, Insta360, HoverAir, FeiyuTech, and AgfaPhoto are trademarks of their respective owners.",
};

// Downloads go out by email: the visitor enters an address and the mail
// service (website/api/download-link.js) sends a link to the installer for
// their system. Set `mailEndpoint` to that service's URL once it is deployed,
// and `turnstileSiteKey` to the Cloudflare Turnstile widget's site key (the
// service refuses requests without a Turnstile token). Until both are set the
// form says email delivery isn't set up yet.
export const downloads = {
  mailEndpoint: null,
  turnstileSiteKey: null,
  version: "2.0.0",
  cameraModels: [
    { label: "DJI Osmo Pocket", models: ["Osmo Pocket 4 Pro", "Osmo Pocket 4", "Osmo Pocket 3"] },
    { label: "DJI Osmo Action", models: ["Osmo Action 6", "Osmo Action 5 Pro", "Osmo Action 4", "Osmo Action 3", "Osmo Action 2", "Osmo Action", "Osmo Nano"] },
    { label: "HoverAir (Flying Camera)", models: ["HoverAir Versa", "HoverAir X1 ProMax", "HoverAir X1 Pro", "HoverAir X1"] },
    { label: "FeiyuTech (Modular Pocket)", models: ["Feiyu Pocket 3", "Feiyu Pocket 2S"] },
    { label: "AgfaPhoto", models: ["AgfaPhoto Realishot", "AgfaPhoto Action Cam 4K"] },
    { label: "GoPro", models: ["GoPro HERO13 Black", "GoPro HERO12 Black", "GoPro HERO11 Black", "GoPro HERO10 Black", "GoPro HERO9 Black", "GoPro HERO", "GoPro MAX"] },
    { label: "Insta360 (Phone Relay)", models: ["Insta360 X5", "Insta360 X4", "Insta360 X3", "Insta360 Ace Pro 2", "Insta360 Ace Pro", "Insta360 GO 3S", "Insta360 GO 3", "Osmo 360"] },
  ],
  systems: [
    {
      id: "mac",
      name: "macOS",
      req: "macOS 11 or later · Apple silicon (M1 and newer)",
      how: "Open the .dmg and drag the app into Applications.",
      files: [
        { app: "Offload", file: "Offload.dmg", note: "Camera → Mac" },
      ],
    },
    {
      id: "ipad",
      name: "iPad",
      req: "iPadOS 16 or later",
      how: "Download from the App Store.",
      files: [
        { app: "Offload", file: "App Store", note: "Camera → iPad" },
      ],
    },
    {
      id: "android-tablet",
      name: "Android tablet",
      req: "Android 8 or later · tablet",
      how: "Download from Google Play.",
      files: [
        { app: "Offload", file: "Google Play", note: "Camera → tablet" },
      ],
    },
    {
      id: "windows",
      name: "Windows",
      soon: true,
      req: "Windows 10 or 11 · 64-bit",
      how: "Run the setup and follow the wizard. It adds Start-menu and desktop shortcuts and an uninstaller.",
      files: [
        { app: "Offload", file: "Offload-Setup.exe", note: "Camera → PC" },
      ],
    },
    {
      id: "ubuntu",
      name: "Ubuntu",
      soon: true,
      req: "Ubuntu 22.04 or later · 64-bit",
      how: "Double-click the .deb to install it in the App Center (or: sudo apt install ./offload_amd64.deb), or run the AppImage.",
      files: [
        { app: "Offload", file: "offload_amd64.deb", note: "Camera → PC" },
        { app: "Offload", file: "Offload.AppImage", note: "Any distro" },
      ],
    },
  ],
};
