#!/usr/bin/env python3
"""Real native window acceptance using an isolated empty profile."""
import argparse
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile

PAGES = ("Dashboard", "Backup", "Archivi", "Ripristina", "Storage chunk", "Plugin",
         "Server e agenti", "Vault e chiavi", "Aggiornamenti", "Impostazioni", "About")
BACKENDS = {"linux-xvfb": "Linux", "macos-native": "Darwin",
            "windows-llvmpipe": "Windows", "windows-warp": "Windows"}

def verify_output(stdout, backend):
    lines = stdout.splitlines()
    actual = [line.removeprefix("RUST_GUI_PAGE_SMOKE=") for line in lines
              if line.startswith("RUST_GUI_PAGE_SMOKE=")]
    if tuple(actual) != PAGES:
        raise ValueError("native GUI did not traverse the exact ordered page set")
    renderers = [line for line in lines if line.startswith("MULTI_BACKUP_GUI_RENDERER=")]
    if backend == "windows-llvmpipe":
        if len(renderers) != 1 or not renderers[0].startswith(
            "MULTI_BACKUP_GUI_RENDERER=Windows_Mesa_LLVMpipe actual="
        ) or "llvmpipe" not in renderers[0].split(" actual=", 1)[1].lower():
            raise ValueError("actual LLVMpipe renderer not proven")
    elif backend == "windows-warp":
        if len(renderers) != 1 or not renderers[0].startswith(
            "MULTI_BACKUP_GUI_RENDERER=Windows_D3D12_WARP name="
        ):
            raise ValueError("actual D3D12 WARP renderer not proven")
    elif renderers:
        raise ValueError("unexpected Windows renderer marker on non-Windows runner")

def profile_env(root):
    env = {k: v for k, v in os.environ.items()
           if not k.startswith("MULTI_BACKUP_")
           and k.upper() not in {"GITHUB_TOKEN", "GH_TOKEN", "DROPBOX_ACCESS_TOKEN",
                                 "AWS_ACCESS_KEY_ID", "AWS_SECRET_ACCESS_KEY", "AWS_SESSION_TOKEN"}}
    for key, subdir in {"HOME": "home", "USERPROFILE": "home", "APPDATA": "roaming",
                        "LOCALAPPDATA": "local", "XDG_CONFIG_HOME": "config",
                        "XDG_CACHE_HOME": "cache", "XDG_DATA_HOME": "data"}.items():
        path = root / subdir
        path.mkdir(mode=0o700, exist_ok=True)
        env[key] = str(path)
    return env

def run(binary, backend, mesa_dll):
    if platform.system() != BACKENDS[backend]:
        raise ValueError("requested backend unavailable on this operating system")
    if os.environ.get("GITHUB_ACTIONS") != "true" or os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
        raise ValueError("GUI acceptance restricted to disposable GitHub-hosted CI")
    binary = binary.resolve(strict=True)
    if not binary.is_file():
        raise ValueError("native executable unavailable")
    if (mesa_dll is not None) != (backend == "windows-llvmpipe"):
        raise ValueError("exactly the LLVMpipe run needs its pinned Mesa DLL")
    with tempfile.TemporaryDirectory(prefix="mb-gui-runtime-") as directory:
        root = Path(directory)
        env = profile_env(root)
        if backend == "windows-llvmpipe":
            source = mesa_dll.resolve(strict=True)
            if source.name.lower() != "opengl32.dll" or not source.is_file():
                raise ValueError("pinned OpenGL DLL required")
            stage = root / "app"
            stage.mkdir(mode=0o700)
            binary = Path(shutil.copy2(binary, stage / binary.name))
            shutil.copy2(source, stage / "opengl32.dll")
            env["MULTI_BACKUP_FORCE_LLVMPIPE"] = "1"
        elif backend == "windows-warp":
            env["MULTI_BACKUP_FORCE_WARP"] = "1"
        elif backend == "linux-xvfb":
            env.update(LIBGL_ALWAYS_SOFTWARE="1", NO_AT_BRIDGE="1")
        selftest = subprocess.run([str(binary), "--self-test"], env=env, cwd=root,
                                  capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=30)
        if selftest.returncode or "Native Rust GUI self-test OK" not in selftest.stdout.splitlines():
            raise ValueError("native executable self-test failed")
        command = [str(binary), "--smoke"]
        if backend == "linux-xvfb":
            command = ["xvfb-run", "-a", "-s", "-screen 0 1440x900x24", "timeout", "60", *command]
        result = subprocess.run(command, env=env, cwd=root, capture_output=True,
                                text=True, encoding="utf-8", errors="replace", timeout=75)
        if result.returncode:
            # Empty profile; renderer diagnostics only, no arbitrary UI/path content.
            print(f"Native GUI exited with code {result.returncode}")
            raise ValueError("native window did not open, render and close")
        verify_output(result.stdout, backend)
        if list(root.rglob("*.agevault")) or list(root.rglob("native-settings.json")):
            raise ValueError("read-only smoke unexpectedly created vault or preferences")
        print(f"DESKTOP_RUNTIME_ACCEPTANCE=PASS_{backend.upper().replace('-', '_')}")
        print("DESKTOP_RUNTIME_PAGES=11")

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--backend", required=True, choices=BACKENDS)
    parser.add_argument("--mesa-dll", type=Path)
    args = parser.parse_args()
    run(args.binary, args.backend, args.mesa_dll)

if __name__ == "__main__":
    main()
