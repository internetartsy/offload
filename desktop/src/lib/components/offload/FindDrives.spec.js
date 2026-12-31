import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";

const api = vi.hoisted(() => ({
  listDrives: vi.fn(),
  findNetworkDrives: vi.fn(),
  findSimilarPhotos: vi.fn(),
  reveal: vi.fn(),
}));
vi.mock("$lib/native.js", () => ({ api }));

import FindDrives from "./FindDrives.svelte";
import SimilarPhotos from "./SimilarPhotos.svelte";

const SSD = { name: "Shuttle SSD", mount_point: "/Volumes/Shuttle", file_system: "apfs", total_bytes: 1e12, free_bytes: 4e11, removable: true };
const NAS = { name: "Studio NAS", kind: "webdav", host: "nas.local", port: 5005, url: "http://192.168.1.20:5005/" };

describe("FindDrives", () => {
  afterEach(() => {
    cleanup();
    vi.clearAllMocks();
  });

  it("lists plugged-in drives and hands the picked one back", async () => {
    api.listDrives.mockResolvedValue({ drives: [SSD] });
    const onDrive = vi.fn();
    render(FindDrives, { props: { onDrive } });
    await fireEvent.click(screen.getByText("Find my drives"));
    await fireEvent.click(await screen.findByLabelText("Use Shuttle SSD"));
    expect(onDrive).toHaveBeenCalledWith(SSD);
    expect(api.findNetworkDrives).not.toHaveBeenCalled();
  });

  it("lists servers on the network and hands the picked one back", async () => {
    api.findNetworkDrives.mockResolvedValue({ found: [NAS] });
    const onServer = vi.fn();
    render(FindDrives, { props: { onServer } });
    await fireEvent.click(screen.getByText("Find on my network"));
    expect(await screen.findByText("WebDAV · nas.local")).toBeTruthy();
    await fireEvent.click(screen.getByLabelText("Set up Studio NAS"));
    expect(onServer).toHaveBeenCalledWith(NAS);
    expect(api.listDrives).not.toHaveBeenCalled();
  });

  it("says so when nothing answers, and shows a failure", async () => {
    api.findNetworkDrives.mockResolvedValueOnce({ found: [] }).mockRejectedValueOnce(new Error("Local network access is off"));
    render(FindDrives, { props: { onServer: () => {} } });
    await fireEvent.click(screen.getByText("Find on my network"));
    expect(await screen.findByText("No server answered on this network.")).toBeTruthy();
    await fireEvent.click(screen.getByText("Look again"));
    expect(await screen.findByText("Local network access is off")).toBeTruthy();
  });
});

describe("SimilarPhotos", () => {
  afterEach(() => {
    cleanup();
    vi.clearAllMocks();
  });

  it("lists sets of look-alike photos and deletes nothing", async () => {
    api.findSimilarPhotos.mockResolvedValue({ photos: 3, compared: 3, unreadable: 0, groups: [["/s/DJI_1.JPG", "/s/DJI_2.JPG"]] });
    api.reveal.mockResolvedValue();
    render(SimilarPhotos);
    await fireEvent.click(screen.getByText("Find look-alike photos"));
    expect(await screen.findByText(/1 set of look-alike photos among 3/)).toBeTruthy();
    await fireEvent.click(screen.getByText("DJI_2.JPG"));
    expect(api.reveal).toHaveBeenCalledWith("/s/DJI_2.JPG");
  });
});
