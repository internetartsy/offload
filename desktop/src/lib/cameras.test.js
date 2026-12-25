import { test } from "node:test";
import assert from "node:assert/strict";
import { settingsCameraGroups } from "./cameras.js";

const dji = [
  "Osmo Pocket 4 Pro", "Osmo Pocket 4", "Osmo Pocket 3",
  "Osmo Action 6", "Osmo Action 5 Pro", "Osmo Action 4", "Osmo Nano",
];
const gopro = [
  "HERO13 Black", "HERO12 Black", "HERO11 Black", "HERO11 Black Mini", "HERO10 Black", "HERO9 Black",
  "MAX 2", "MISSION 1 Pro", "MISSION 1", "LIT HERO",
];

test("Settings lists only the requested cameras in display order, preserving engine verdicts", () => {
  const cameras = [
    ...dji.map((name) => ({ vendor: "DJI", name, route: "direct", verified: name === "Osmo Pocket 3" })),
    ...gopro.map((name) => ({ vendor: "GoPro", name, route: "planned", verified: false })),
    { vendor: "DJI", name: "Osmo Action" },
    { vendor: "DJI", name: "Osmo Action 3", route: "planned" },
    { vendor: "DJI", name: "Osmo Action 2", route: "planned" },
    { vendor: "DJI", name: "Osmo 360" },
    { vendor: "Canon", name: "Canon PowerShot V10" },
    { vendor: "Other", name: "Osmo Pocket 3" },
  ];
  const groups = settingsCameraGroups(cameras.toReversed());
  assert.deepEqual(groups.map((g) => g.label), ["DJI Osmo", "GoPro · coming soon"]);
  assert.deepEqual(groups.map((g) => g.cameras.map((c) => c.name)), [dji, gopro]);
  assert.equal(groups[0].cameras[2], cameras[2]);
  assert.ok(groups[1].cameras.every((c) => c.route === "planned" && !c.verified));
});

test("Settings never invents support for a camera absent from the engine", () => {
  assert.deepEqual(settingsCameraGroups([]).map((g) => g.cameras), [[], []]);
  const camera = { vendor: "DJI", name: "Osmo Nano", verified: false };
  assert.deepEqual(settingsCameraGroups([camera])[0].cameras, [camera]);
});
