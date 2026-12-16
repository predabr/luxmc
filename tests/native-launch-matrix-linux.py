import json
import os
import queue
import re
import shutil
import signal
import subprocess
import threading
import time
from pathlib import Path


binary = Path(os.environ["LUXMC_NATIVE_BINARY"]).resolve(strict=True)
output = Path(os.environ["LUXMC_VALIDATION_OUTPUT"]).resolve()
output.parent.mkdir(parents=True, exist_ok=True)
cases = set(filter(None, os.environ.get("LUXMC_VALIDATION_CASES", "").split(",")))
responses = queue.Queue()
results = []
created = []
owned_pid = None
identifier = 0
managed_base = None

command = [str(binary), "--daemon"]
use_xvfb = os.environ.get("LUXMC_USE_XVFB", "1") != "0"
daemon_env = os.environ.copy()
if use_xvfb:
    xvfb_run = shutil.which("xvfb-run")
    if not xvfb_run:
        raise SystemExit("Install Xvfb to run this validation with an isolated virtual display.")
    command = [xvfb_run, "-a", "-s", "-screen 0 1280x720x24", *command]
    daemon_env.pop("WAYLAND_DISPLAY", None)
    daemon_env["GDK_BACKEND"] = "x11"
elif not os.environ.get("DISPLAY") and not os.environ.get("WAYLAND_DISPLAY"):
    raise SystemExit("Set DISPLAY/WAYLAND_DISPLAY or enable Xvfb with LUXMC_USE_XVFB=1.")

process = subprocess.Popen(
    command,
    stdin=subprocess.PIPE,
    stdout=subprocess.PIPE,
    stderr=subprocess.DEVNULL,
    text=True,
    encoding="utf8",
    start_new_session=True,
    env=daemon_env,
)


def read_responses():
    for line in process.stdout:
        try:
            responses.put(json.loads(line))
        except json.JSONDecodeError:
            continue


threading.Thread(target=read_responses, daemon=True).start()


def call(command_name, args=None):
    global identifier
    identifier += 1
    request_id = identifier
    process.stdin.write(json.dumps({"id": request_id, "command": command_name, "args": args or {}}) + "\n")
    process.stdin.flush()
    deadline = time.monotonic() + 900
    while time.monotonic() < deadline:
        try:
            response = responses.get(timeout=min(10, deadline - time.monotonic()))
        except queue.Empty:
            if process.poll() is not None:
                raise RuntimeError("Native daemon exited")
            continue
        if response.get("id") == request_id:
            if response.get("error"):
                raise RuntimeError(redact(str(response["error"])))
            return response["result"]
    raise TimeoutError(command_name)


def redact(value):
    return re.sub(r"(?i)(access.?token|session id|authorization)[^\n]*", "[redacted]", value)[:800]


def alive(pid):
    try:
        stat = Path(f"/proc/{pid}/stat").read_text(encoding="utf8")
        state = stat.rsplit(")", 1)[1].strip().split()[0]
        return state != "Z"
    except (FileNotFoundError, ProcessLookupError, IndexError):
        return False


def stop_owned():
    global owned_pid
    if owned_pid and alive(owned_pid):
        try:
            os.kill(owned_pid, signal.SIGTERM)
            deadline = time.monotonic() + 10
            while time.monotonic() < deadline and alive(owned_pid):
                time.sleep(0.2)
            if alive(owned_pid):
                os.kill(owned_pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
    owned_pid = None
    time.sleep(1)


def save():
    output.write_text(json.dumps(results, indent=2), encoding="utf8")


def launch(profile, account_id):
    global owned_pid
    print(json.dumps({"testing": profile["name"], "version": profile["mcVersion"], "loader": profile["loader"]}), flush=True)
    started = time.monotonic()
    report = {
        "name": profile["name"],
        "profileId": profile["id"],
        "version": profile["mcVersion"],
        "loader": profile["loader"],
        "loaderVersion": profile.get("loaderVersion"),
    }
    try:
        result = call(
            "launch_game",
            {"request": {"versionId": profile["mcVersion"], "profileId": profile["id"], "accountId": account_id, "enableVulkan": False}},
        )
        owned_pid = result["pid"]
        report["preparationSeconds"] = round(time.monotonic() - started, 2)
        deadline = time.monotonic() + 240
        content = ""
        while time.monotonic() < deadline:
            content = ""
            for name in ["latest.log", "luxmc_game.log"]:
                path = Path(profile["gameDir"]) / "logs" / name
                if path.exists():
                    content += path.read_text(encoding="utf8", errors="replace")[-200000:]
            if not alive(owned_pid):
                report["status"] = "exited_before_ready"
                errors = [line for line in content.splitlines() if any(marker in line for marker in ["Caused by:", "Exception", "Error:", "/FATAL]", "GLFW error"])]
                report["errors"] = [redact(line) for line in errors[-8:]]
                break
            atlas = bool(re.search(r"Created:.*(?:atlas|textures)|Created.*textures-atlas", content, re.I))
            sound = bool(re.search(r"Sound (?:engine|library|system)|OpenAL initialized", content, re.I))
            if atlas and sound:
                time.sleep(5)
                if alive(owned_pid):
                    report["status"] = "resources_ready_process_alive"
                    report["readySeconds"] = round(time.monotonic() - started, 2)
                    break
            time.sleep(1)
        else:
            report["status"] = "readiness_timeout"
        report["agentLoaded"] = "Luxmc" in content
    except Exception as error:
        report["status"] = "launch_failed"
        report["error"] = redact(str(error))
    finally:
        stop_owned()
        results.append(report)
        save()
        print(json.dumps(report), flush=True)


try:
    initialized = call("app_init")
    managed_base = Path(call("app_data_directory")).resolve() / "instances"
    account = initialized.get("account") or {}
    account_id = account.get("id")
    if not account_id:
        raise RuntimeError("Sign in to a Minecraft account before running this full-game validation.")

    matrix = [
        ("vanilla", "1.21.1", "vanilla"),
        ("fabric", "1.21.1", "fabric"),
        ("quilt", "1.21.1", "quilt"),
        ("forge", "1.20.1", "forge"),
        ("neoforge", "1.21.1", "neoforge"),
        ("neoforge-legacy", "1.20.1", "neoforge"),
    ]
    for case, version, loader in matrix:
        if cases and case not in cases and loader not in cases:
            continue
        loader_version = None
        if loader != "vanilla":
            available = call("loaders_versions", {"loader": loader, "gameVersion": version})["versions"]
            if loader == "neoforge" and version == "1.20.1":
                available = [item for item in available if item["id"].startswith("1.20.1-")]
            if not available:
                raise RuntimeError(f"No {loader} versions are available for Minecraft {version}.")
            loader_version = next((item["id"] for item in available if item["stable"]), available[0]["id"])
        profile = call(
            "profiles_create",
            {"input": {
                "name": "Luxmc validation " + case + " " + str(time.time_ns()),
                "mcVersion": version,
                "loader": loader,
                "loaderVersion": loader_version,
                "ramMb": 4096,
                "autoOptimize": True,
                "resolutionW": 960,
                "resolutionH": 540,
            }},
        )
        created.append(profile)
        launch(profile, account_id)
finally:
    stop_owned()
    base = managed_base.resolve() if managed_base else None
    for profile in created:
        directory = Path(profile["gameDir"]).resolve()
        expected = (base / profile["id"] / ".minecraft").resolve() if base else None
        if expected and directory == expected and directory.parent.name == profile["id"] and profile["name"].startswith("Luxmc validation "):
            try:
                call("profiles_delete", {"id": profile["id"]})
            except Exception as error:
                print(json.dumps({"cleanupError": redact(str(error)), "profileId": profile["id"]}), flush=True)
    process.terminate()
    try:
        process.wait(timeout=10)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait(timeout=5)
    save()

if any(item.get("status") != "resources_ready_process_alive" for item in results):
    raise SystemExit(1)
