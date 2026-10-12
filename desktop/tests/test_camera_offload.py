"""A full offload against the stand-in camera: pair, list, copy, resume, skip."""

import time
from pathlib import Path

import pytest

from camera.datalink import CameraLink
from camera.models import MODELS
from camera.offload import Environment, Offload
from camera.simulator import FakeCamera, FakePairing


@pytest.fixture
def cam():
    camera = FakeCamera(file_size=150_000).start()
    yield camera
    camera.stop()


def _env(cam, dest: Path, join=lambda c, l: True, reachable=lambda: True) -> Environment:
    return Environment(
        destination=dest,
        pairing=lambda _a, on_event, log: FakePairing(on_event, log, approve_after=0.05),
        join=join,
        reachable=reachable,
        link=lambda _m, log: CameraLink(port=cam.udp_port, ip="127.0.0.1", poke_port=cam.poke_port, log=log),
        http_host="127.0.0.1",
        http_port=cam.http_port,
        manual_join_timeout=5,
    )


def _run(env) -> dict:
    job = Offload("demo", "Demo camera", MODELS[0x0022], env)
    job.start()
    job.join(120)
    assert job.finished, "offload did not finish"
    return job.snapshot()


def test_offload_copies_everything_resumes_and_then_skips(cam, tmp_path):
    cam.drop_after = 60_000  # every file's first transfer is cut part-way
    first = _run(_env(cam, tmp_path))
    assert first["phase"] == "done", first["error"]
    assert first["totals"]["copied"] == 45 and first["totals"]["failed"] == 0
    assert [s["status"] for s in first["steps"]] == ["done"] * 4
    for f in first["files"]:
        assert Path(tmp_path, f["name"]).read_bytes() == cam.content(f["path"])
    assert any("resuming" in line for line in first["log"]), "dropped transfers should resume"
    assert not list(tmp_path.glob("*.part"))

    second = _run(_env(cam, tmp_path))
    assert second["phase"] == "done"
    assert second["totals"]["skipped"] == 45 and second["totals"]["copied"] == 0


def test_manual_join_waits_for_the_camera(cam, tmp_path):
    calls = {"n": 0}

    def reachable():
        calls["n"] += 1
        return calls["n"] > 2  # the person joins by hand a moment later

    snap = _run(_env(cam, tmp_path, join=lambda c, l: False, reachable=reachable))
    assert snap["phase"] == "done"
    assert snap["wifi"]["password"] is None, "password is only shown while waiting"


def test_cancel_stops_the_job(cam, tmp_path):
    job = Offload("demo", "Demo camera", MODELS[0x0022], _env(cam, tmp_path))
    job.start()
    job.cancel()
    job.join(30)
    assert job.snapshot()["phase"] == "cancelled"


@pytest.mark.parametrize("name,expected", [
    ("DJI_20260714225011_0078_D.MP4", "DJI_20260714225011_0078_D.MP4"),
    ("../../etc/passwd", "passwd"),
    ("..", None),
    ("a b/c?d.MP4", "c_d.MP4"),
    (".hidden.MP4", "hidden.MP4"),
])
def test_camera_file_names_are_made_safe(name, expected):
    from camera.offload import safe_name

    got = safe_name(name)
    assert "/" not in got and got not in ("", ".", "..")
    if expected:
        assert got == expected
    assert safe_name(name) == got, "must be stable so re-runs recognise the file"


def test_wrong_storage_guess_falls_back_to_the_other_mount(cam, tmp_path, monkeypatch):
    from camera import manifest

    real_collect = manifest.collect

    def wrong_store(raw):
        files, slices = real_collect(raw)
        for f in files:
            f.storage = 0  # the demo camera only serves storage 1
        return files, slices

    monkeypatch.setattr(manifest, "collect", wrong_store)
    snap = _run(_env(cam, tmp_path))
    assert snap["phase"] == "done", snap["error"]
    assert snap["totals"]["copied"] == 45
    assert any("trying storage 1" in line for line in snap["log"])


def test_stops_cleanly_when_the_disk_would_fill(cam, tmp_path, monkeypatch):
    import shutil as _shutil
    from collections import namedtuple

    usage = namedtuple("usage", "total used free")
    calls = {"n": 0}

    def fake_usage(_path):
        calls["n"] += 1
        # room for the first three files only
        return usage(10**12, 0, (2 * 1024**3) if calls["n"] <= 3 else 1024**3 + 1000)

    monkeypatch.setattr(_shutil, "disk_usage", fake_usage)
    snap = _run(_env(cam, tmp_path))
    assert snap["phase"] == "error"
    assert "Not enough disk space" in snap["error"]
    assert snap["totals"]["copied"] == 3
    assert not list(tmp_path.glob("*.part")), "no half-written file is left behind"


def test_moved_files_are_still_recognised(cam, tmp_path):
    first_home = tmp_path / "old"
    _run(_env(cam, first_home))
    new_home = tmp_path / "new"
    first_home.rename(new_home)  # the person moves the whole folder
    snap = _run(_env(cam, new_home))
    assert snap["totals"]["skipped"] == 45 and snap["totals"]["copied"] == 0


def test_sort_by_quality_creates_folders_and_reuses_them(cam, tmp_path):
    env = _env(cam, tmp_path)
    env.sort_by_quality = True
    first = _run(env)
    assert first["phase"] == "done", first["error"]
    folders = sorted(p.name for p in tmp_path.iterdir() if p.is_dir())
    assert folders == ["4K 30fps Landscape", "4K 60fps Landscape"]  # the Pocket 4 fixture
    assert len(list((tmp_path / "4K 60fps Landscape").glob("*.MP4"))) == 34
    assert not list(tmp_path.glob("*.MP4")), "nothing loose in the top folder"
    second = _run(env)
    assert second["totals"]["skipped"] == 45


def test_unfinished_loose_file_resumes_inside_its_folder(cam, tmp_path):
    env = _env(cam, tmp_path)
    env.sort_by_quality = True
    name = "DJI_20260802195620_0122_D.MP4"  # newest clip in the fixture, 4K 60fps
    loose = tmp_path / (name + ".part")
    loose.write_bytes(cam.content(f"DCIM/DJI_001/{name}")[:50_000])
    snap = _run(env)
    assert snap["phase"] == "done"
    assert not loose.exists()
    done = tmp_path / "4K 60fps Landscape" / name
    assert done.read_bytes() == cam.content(f"DCIM/DJI_001/{name}")


def _wait_for(job, predicate, timeout=30):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        state = job.snapshot()
        if predicate(state):
            return state
        time.sleep(0.02)
    raise AssertionError(f"timed out in phase {job.snapshot()['phase']}")


def _choosing_job(cam, dest):
    env = _env(cam, dest)
    env.choose = True
    job = Offload("demo", "Demo camera", MODELS[0x0022], env)
    job.start()
    state = _wait_for(job, lambda s: s["phase"] == "choosing")
    return job, state


def test_choosing_copies_only_the_picked_files(cam, tmp_path):
    job, state = _choosing_job(cam, tmp_path)
    assert not list(tmp_path.glob("*.MP4")), "nothing moves before the choice"
    picked = [f["path"] for f in state["files"][:3]]
    assert job.select(picked) == 3
    job.join(60)
    done = job.snapshot()
    assert done["phase"] == "done", done["error"]
    assert done["totals"]["copied"] == 3 and done["totals"]["unselected"] == 42
    assert sorted(p.name for p in tmp_path.glob("*.MP4")) == sorted(f["name"] for f in done["files"][:3])


def test_choosing_nothing_copies_nothing(cam, tmp_path):
    job, _ = _choosing_job(cam, tmp_path)
    assert job.select([]) == 0
    job.join(30)
    done = job.snapshot()
    assert done["phase"] == "done" and done["totals"]["copied"] == 0
    assert not list(tmp_path.glob("*.MP4"))


def test_cancel_while_choosing(cam, tmp_path):
    job, _ = _choosing_job(cam, tmp_path)
    job.cancel()
    job.join(10)
    assert job.snapshot()["phase"] == "cancelled"


def test_select_is_refused_outside_choosing(cam, tmp_path):
    job = Offload("demo", "Demo camera", MODELS[0x0022], _env(cam, tmp_path))
    with pytest.raises(ValueError):
        job.select([])


def test_stop_one_file_mid_copy_then_resume_it(tmp_path):
    camera = FakeCamera(file_size=6 * 1024 * 1024).start()  # slow enough to stop mid-way
    try:
        job, state = _choosing_job(camera, tmp_path)
        first, second = state["files"][0], state["files"][1]
        job.select([first["path"], second["path"]])
        _wait_for(job, lambda s: s["files"][0]["status"] == "copying" and s["files"][0]["received"] > 0)
        assert job.stop_file(first["path"])
        state = _wait_for(job, lambda s: s["files"][0]["status"] == "stopped")
        partial = state["files"][0]["received"]
        assert 0 < partial < first["size"]
        assert list(tmp_path.glob("*.part")), "a stopped file keeps its partial copy"
        # The job carries on with the next file, and the stopped one can come back.
        assert job.resume_file(first["path"])
        job.join(60)
        done = job.snapshot()
        assert done["phase"] == "done", done["error"]
        assert [f["status"] for f in done["files"][:2]] == ["done", "done"]
        assert Path(tmp_path, first["name"]).read_bytes() == camera.content(first["path"])
        assert any("stopped at" in line for line in done["log"])
    finally:
        camera.stop()


def test_stop_a_waiting_file_skips_it(tmp_path):
    camera = FakeCamera(file_size=3 * 1024 * 1024).start()
    try:
        job, state = _choosing_job(camera, tmp_path)
        paths = [f["path"] for f in state["files"][:3]]
        job.select(paths)
        assert job.stop_file(paths[2])
        job.join(60)
        done = job.snapshot()
        assert [f["status"] for f in done["files"][:3]] == ["done", "done", "stopped"]
        assert done["totals"]["stopped"] == 1
        assert not Path(tmp_path, done["files"][2]["name"]).exists()
    finally:
        camera.stop()
