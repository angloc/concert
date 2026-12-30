# Install Concert on x86-64 Linux

Use the ZIP from the [Concert release](https://github.com/angloc/concert/releases) and its `SHA256SUMS`. The executable links musl statically. Running Concert needs no checkout, Python installation or network access.

## Unpack a release

In the download directory, set `version` to the release tag without its initial `v`. Keep any release candidate suffix. Install into a fresh directory so an older resource cannot survive an upgrade.

```bash
version=1.2.3-rc.1
archive="concert_${version}_linux_amd64.zip"
awk -v name="$archive" '$2 == name' SHA256SUMS | sha256sum -c - &&
  mkdir "concert-$version" &&
  unzip -q "$archive" -d "concert-$version"
```

Only continue if verification and extraction succeeded. Set the command and resource locations for this shell.

```bash
prefix="$PWD/concert-$version/concert"
export PATH="$prefix/bin:$PATH"
export CONCERT_PATH="$prefix/share/concert"
concert --version
cat "$CONCERT_PATH/VERSION"
```

Both values must equal `$version`. Keep the archive checksum with the project to identify the exact release. The command also finds `../share/concert` relative to its own directory. Set `CONCERT_PATH` explicitly when deploying the resource tree separately.

## Try a private copy

From a writable directory, copy the example into a fresh folder.

```bash
mkdir my-song && cp -R "$CONCERT_PATH/songs/row-home/." my-song/
chmod -R u+w my-song
cd my-song
```

Follow [Compare authored readings](../user/README.md#compare-authored-readings) to point the copy at its own inputs, check the resolved paths and audition a line. Only edit your copy. Recordings and downloaded projects belong in the workspace.

## ReCLI package layout

The stable executable member is `concert/bin/concert`. Preserve the complete `concert/share/concert` tree as a read-only unit. It holds the resource folders, shared data, schemas, examples, [guides](../user/README.md) and `skills/`. Start with [concert](../../skills/concert/SKILL.md). Keep the relative paths between skills and references intact. ReCLI registration and live skill discovery are separate deployment work.
