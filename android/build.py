"""Build the Android MVP, including the SDK for on-device system inference."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from zipfile import ZipFile


ROOT = Path(__file__).resolve().parent.parent
APP = ROOT / "android/app/src/main"
ANDROID_API = 26
NDK_VERSION = "28.2.13676358"
TARGETS = {"arm64-v8a": "aarch64-linux-android", "x86_64": "x86_64-linux-android"}


def binary(directory, name):
    return directory / (name + (".exe" if os.name == "nt" else ""))


def run(*args, env=None):
    subprocess.run([str(arg) for arg in args], cwd=ROOT, env=env, check=True)

def build_worker(triple, clang, llvm, output):
    target = triple.replace("-", "_")
    api = f"{triple}{ANDROID_API}"
    env = dict(os.environ, CARGO_TARGET_DIR=str(output / "cargo"))
    env.update({
        f"CC_{target}": str(clang),
        f"CFLAGS_{target}": "--target=" + api,
        f"AR_{target}": str(binary(llvm, "llvm-ar")),
        f"CARGO_TARGET_{target.upper()}_LINKER": str(clang),
        "CARGO_ENCODED_RUSTFLAGS": f"-Clink-arg=--target={api}\x1f-Clink-arg=-Wl,-z,max-page-size=16384",
    })
    run("cargo", "rustc", "--locked", "-p", "mocon", "--lib", "--target", triple,
        "--no-default-features", "--features", "foreground-worker,webrtc", "--crate-type", "cdylib", env=env)
    return output / "cargo" / triple / "debug/libmocon.so"


def build_llama(source, ndk, abi, output):
    if source is None:
        raise ValueError("Provide --llama-source or --llama-server.")
    build = output / "llama"
    run("cmake", "-S", source, "-B", build, "-G", "Ninja",
        "-DCMAKE_TOOLCHAIN_FILE=" + str(ndk / "build/cmake/android.toolchain.cmake"),
        "-DANDROID_ABI=" + abi, f"-DANDROID_PLATFORM=android-{ANDROID_API}", "-DANDROID_STL=c++_static",
        "-DCMAKE_BUILD_TYPE=Release", "-DLLAMA_CURL=OFF", "-DLLAMA_BUILD_TESTS=OFF",
        "-DLLAMA_BUILD_EXAMPLES=OFF", "-DLLAMA_BUILD_TOOLS=ON", "-DLLAMA_BUILD_SERVER=ON",
        "-DLLAMA_BUILD_UI=OFF", "-DGGML_OPENMP=OFF", "-DGGML_NATIVE=OFF", "-DGGML_LLAMAFILE=OFF",
        "-DGGML_CCACHE=OFF", "-DBUILD_SHARED_LIBS=OFF")
    run("cmake", "--build", build, "--target", "llama-server")
    return build / "bin/llama-server"


def package(args):
    if bool(args.valen_worker) != bool(args.valen_head):
        raise ValueError("Provide both --valen-worker and --valen-head for local recommendation.")
    if args.filens_sdk and not (args.filens_sdk / "src/main/assets/filens/mobile.html").is_file():
        raise ValueError("Point --filens-sdk at the prepared Android SDK's filens-preview module.")
    sdk, jdk = args.sdk.resolve(), args.jdk.resolve()
    output = ROOT / "target/android" / args.abi
    output.mkdir(parents=True, exist_ok=True)
    gradle = args.gradle or shutil.which("gradle")
    if not gradle:
        raise ValueError("Install Gradle 9.4.1 or provide --gradle.")
    ndk = sdk / "ndk" / NDK_VERSION
    family = "windows-x86_64" if os.name == "nt" else (
        "darwin-x86_64" if os.uname().sysname == "Darwin" else "linux-x86_64")
    llvm = ndk / "toolchains/llvm/prebuilt" / family / "bin"
    clang = binary(llvm, "clang")
    triple = TARGETS[args.abi]
    worker = args.worker or build_worker(triple, clang, llvm, output)
    llama = args.llama_server or build_llama(args.llama_source, ndk, args.abi, output)
    with tempfile.TemporaryDirectory(dir=output) as temporary:
        stage = Path(temporary)
        jni = stage / "jni" / args.abi
        jni.mkdir(parents=True)
        worker_lib = jni / "libmocon.so"
        llama_executable = jni / "libmocon_llama_server.so"
        shutil.copyfile(worker, worker_lib)
        shutil.copyfile(llama, llama_executable)
        bridge = jni / "libmocon_worker_bridge.so"
        flags = ["-DMOCON_LOCAL_INTENT"] if args.valen_worker else []
        run(clang, f"--target={triple}{ANDROID_API}", "-Wall", "-Wextra", "-Werror", "-shared",
            "-fPIC", "-Wl,-z,max-page-size=16384", "-Wl,--no-undefined",
            *flags, "-I", ROOT / "crates/mocon/include", APP / "c/worker_bridge.c", "-L", jni, "-lmocon", "-o", bridge)
        if args.valen_worker:
            shutil.copyfile(args.valen_worker, jni / "libmocon_valen_worker.so")
            assets = stage / "assets/valen"
            assets.mkdir(parents=True)
            shutil.copyfile(args.valen_head, assets / "tool-route.json")
        if args.filens_sdk:
            run("node", ROOT / "examples/filens/mobile-width.mjs",
                args.filens_sdk / "src/main/assets/filens/mobile.js", stage / "assets/filens/mobile.js")
        for file in jni.glob("*.so"):
            run(binary(llvm, "llvm-strip"), "--strip-unneeded", file)
        keystore = output.parent / "debug.jks"
        if not keystore.exists():
            run(binary(jdk / "bin", "keytool"), "-genkeypair", "-keystore", keystore,
                "-storepass", "android", "-keypass", "android", "-alias", "androiddebugkey",
                "-keyalg", "RSA", "-keysize", 2048, "-validity", 3650, "-dname", "CN=Mocon Debug")
        final = output / "mocon-debug.apk"
        build = output / ("gradle-filens" if args.filens_sdk else "gradle")
        env = dict(os.environ, JAVA_HOME=str(jdk), ANDROID_HOME=str(sdk), ANDROID_SDK_ROOT=str(sdk))
        # The SDK's offline assets and native libraries exceed Gradle's default packaging heap.
        filens = [f"-PmoconFilensSdk={args.filens_sdk.resolve()}", "-Dorg.gradle.jvmargs=-Xmx1536m"] if args.filens_sdk else []
        firebase = [f"-PmoconFirebaseConfig={args.firebase_config.resolve()}"] if args.firebase_config else []
        run(gradle, "-p", APP.parents[2], "--project-cache-dir", output / (build.name + "-cache"), "--no-daemon", "--stacktrace",
            "-Pandroid.useAndroidX=true", f"-PmoconStage={stage}", f"-PmoconBuild={build}",
            f"-PmoconKeystore={keystore}", *filens, *firebase, "assembleDebug", env=env)
        staged_apk = stage / final.name
        shutil.copyfile(build / "outputs/apk/debug/mocon-debug.apk", staged_apk)
        if args.filens_sdk:
            with ZipFile(staged_apk) as apk:
                names = apk.namelist()
                if "assets/filens/mobile.html" not in names or not any(
                    name in names for name in ("assets/filens/filens.js.br", "assets/filens/filens.js.gz", "assets/filens/filens.js")
                ):
                    raise RuntimeError("The APK is missing the FiLens SDK runtime.")
                if apk.read("assets/filens/mobile.js") != (stage / "assets/filens/mobile.js").read_bytes():
                    raise RuntimeError("The APK is missing the FiLens mobile layout settings.")
        os.replace(staged_apk, final)
        print(final)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sdk", type=Path, default=os.environ.get("ANDROID_HOME"),
                        required="ANDROID_HOME" not in os.environ)
    parser.add_argument("--jdk", type=Path, default=os.environ.get("JAVA_HOME"),
                        required="JAVA_HOME" not in os.environ)
    parser.add_argument("--gradle", type=Path)
    parser.add_argument("--abi", choices=TARGETS, default="arm64-v8a")
    parser.add_argument("--llama-source", type=Path)
    parser.add_argument("--llama-server", type=Path)
    parser.add_argument("--worker", type=Path)
    parser.add_argument("--valen-worker", type=Path)
    parser.add_argument("--valen-head", type=Path)
    parser.add_argument("--filens-sdk", type=Path)
    parser.add_argument("--firebase-config", type=Path, help="Optional Android google-services.json for task notifications")
    package(parser.parse_args())
