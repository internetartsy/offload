// Settings is a curated list; support and verification still come from the engine.
const GROUPS = [
  {
    vendor: "DJI",
    label: "DJI Osmo",
    names: [
      "Osmo Pocket 4 Pro",
      "Osmo Pocket 4",
      "Osmo Pocket 3",
      "Osmo Action 6",
      "Osmo Action 5 Pro",
      "Osmo Action 4",
      "Osmo Nano",
    ],
  },
  {
    vendor: "GoPro",
    label: "GoPro · coming soon",
    names: [
      "HERO13 Black",
      "HERO12 Black",
      "HERO11 Black",
      "HERO11 Black Mini",
      "HERO10 Black",
      "HERO9 Black",
      "MAX 2",
      "MISSION 1 Pro",
      "MISSION 1",
      "LIT HERO",
    ],
  },
];

export function settingsCameraGroups(cameras) {
  return GROUPS.map(({ vendor, label, names }) => ({
    vendor,
    label,
    cameras: names.flatMap((name) => cameras.filter((c) => c.vendor === vendor && c.name === name)),
  }));
}
