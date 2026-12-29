"""Build a local Windows ZIP from pinned official llama.cpp packages."""
from hashlib import file_digest
from pathlib import Path
from shutil import copyfileobj
from sys import argv
from urllib.request import urlopen
from zipfile import ZipFile, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parent
BASE = "https://github.com/ggml-org/llama.cpp/releases/download/b13805/"
ASSETS = [
    ("CPU", "llama-b13805-bin-win-cpu-x64.zip", "af28a189f4e95251f042aae6cca8a7574164f8bab1f3884db5403ef808d5a1fd"),
    ("Vulkan", "llama-b13805-bin-win-vulkan-x64.zip", "e1a5108f431c6aa7547f0b26a6470044854f774dbb8fc7f61ae4b87241736241"),
    ("CUDA", "llama-b13805-bin-win-cuda-12.4-x64.zip", "267ebf4f6ea3cf84976d3cfdf3f70db975bfe555985054765849256aa8a0448a"),
    ("CUDA", "cudart-llama-bin-win-cuda-12.4-x64.zip", "8c79a9b226de4b3cacfd1f83d24f962d0773be79f1e7b75c6af4ded7e32ae1d6"),
]


def package(binary, cache, output):
    cache.mkdir(parents=True, exist_ok=True)
    for _, name, digest in ASSETS:
        path = cache / name
        if not path.exists():
            with urlopen(BASE + name, timeout=300) as response, path.open("xb") as dest:
                copyfileobj(response, dest)
        with path.open("rb") as source:
            if file_digest(source, "sha256").hexdigest() != digest:
                raise ValueError(f"SHA-256 inválido em {name}")
    with ZipFile(output, "x", compression=ZIP_DEFLATED, compresslevel=1) as package:
        package.write(binary, "CleanUp-AI-Lab.exe")
        package.write(ROOT / "README.md", "README.md")
        package.write(ROOT.parent / "LICENSE", "LICENSE")
        package.write(ROOT / "LICENSE-llama.cpp", "LICENSE-llama.cpp")
        for backend, name, _ in ASSETS:
            with ZipFile(cache / name) as source:
                for entry in source.namelist():
                    if not (entry.endswith(".dll") or entry == "llama-server.exe" or entry.startswith("LICENSE")):
                        continue
                    target = f"runtime/{backend}/{entry}"
                    if target not in package.NameToInfo:
                        with source.open(entry) as data, package.open(target, "w") as dest:
                            copyfileobj(data, dest)
    with ZipFile(output) as result:
        if result.testzip():
            raise ValueError("Falha de CRC")
        for backend, _, _ in ASSETS:
            for name in ("llama-server.exe", "llama-server-impl.dll", "llama.dll"):
                result.getinfo(f"runtime/{backend}/{name}")


if __name__ == "__main__":
    package(*map(Path, argv[1:]))
