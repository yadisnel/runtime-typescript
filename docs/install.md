# Install rt

rt compiles and runs on Linux, on x86_64 and arm64. There is no published release yet, so you build it from the source.

## On Linux

You need git, a C compiler and [rustup](https://rustup.rs). On Debian or Ubuntu, `apt-get install git build-essential curl`
installs the first two.

```sh
git clone https://github.com/yadisnel/runtime-typescript
cd runtime-typescript
scripts/install-from-source.sh
```

The script builds the command and the runtime, and leaves them in `~/.rt/source`. Give it another folder as its argument
if you prefer. Add its `bin` to your path:

```sh
export PATH="$HOME/.rt/source/bin:$PATH"
rt version
rt doctor
```

`rt doctor` says what your machine lacks to build and run programs. It reports that `rt` cannot build for the
other architecture: a build from the source is only for the one of your machine.

To update, run `git pull` and the script again. To uninstall, delete the folder.

## On macOS and Windows

Use a virtual machine with Linux, WSL 2 or a container. This one publishes the port of your program:

```sh
docker run -it --name rt -p 3000:3000 debian:trixie bash
```

Follow the steps for Linux inside it. `docker start -ai rt` opens it again.

## Release builds

`rt build` makes an executable with the debugging information, in little time. `rt build --release` optimizes it with
LLVM, which `rt` needs to have inside:

```sh
scripts/build-llvm.sh ~/llvm-rt
RT_LLVM_DIR=~/llvm-rt scripts/install-from-source.sh
```

The first script needs `cmake`, `ninja` and a C++ compiler too. It compiles LLVM, which takes a long time and several
gigabytes of disk.
