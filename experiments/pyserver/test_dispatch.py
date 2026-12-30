import dispatch


class Clock:
    t = 1000.0

    def __call__(self):
        return self.t


def make():
    clock = Clock()
    d = dispatch.Dispatcher(now=clock)
    d.heartbeat("pc1", "pc", ["python", "git", "rust", "model"])
    d.heartbeat("vps1", "vps", ["python", "git", "rust"])
    return d, clock


def test_pc_first_then_vps_when_pc_is_gone():
    d, clock = make()
    job = d.submit("test", {})
    assert d.take("vps1") is None
    assert d.take("pc1")["id"] == job
    clock.t += 100
    d.heartbeat("vps1", "vps", ["python", "git"])
    assert d.take("vps1")["id"] == job
    assert not d.report("pc1", job, True, "late")


def test_vps_never_builds_rust():
    d, clock = make()
    d.submit("rust-build", {})
    clock.t += 100
    d.heartbeat("vps1", "vps", ["rust"])
    assert d.take("vps1") is None


def test_user_changes_devices():
    d, _ = make()
    d.prefer(["vps", "pc"])
    d.submit("test", {})
    assert d.take("pc1") is None
    assert d.take("vps1") is not None


def test_phone_gets_only_light_jobs():
    clock = Clock()
    d = dispatch.Dispatcher(now=clock)
    d.heartbeat("ph", "phone", ["python", "git", "model", "rust"])
    d.submit("test", {})
    assert d.take("ph") is None
    light = d.submit("light", {})
    assert d.take("ph")["id"] == light


def test_order_is_pc_phone_then_cloud():
    clock = Clock()
    d = dispatch.Dispatcher(now=clock)
    d.heartbeat("cloud", "vps", [])
    d.heartbeat("ph", "phone", [])
    d.submit("light", {})
    assert d.take("cloud") is None
    assert d.take("ph") is not None


def test_status_prefers_pc_and_falls_back_when_it_goes_offline():
    d, clock = make()
    assert d.status()["use"] == "pc"
    clock.t += 100
    d.heartbeat("ph", "phone", [])
    assert d.status()["use"] == "phone"
    assert not d.status()["online"]["pc"]


def test_jobs_spread_over_devices_at_the_same_time():
    d, _ = make()
    d.heartbeat("phone1", "phone", [])
    first, second = d.submit("light", {}), d.submit("light", {})
    assert d.take("phone1") is None  # the PC is free, so it goes first
    assert d.take("pc1")["id"] == first
    assert d.take("phone1")["id"] == second  # the PC is busy, so the phone helps
    assert d.take("pc1") is None
    assert d.report("pc1", first, True, "ok")
