# Qiro's Flatpak

`io.github.kotikdetka.Qiro.yml` builds the Flatpak. It does not compile
Qiro: it unpacks the Linux release tarball for each CPU
(`qiro-linux-<arch>-bundle.tar.gz`, made by `scripts/linux-package.sh`) into
`/app/lib/qiro`, links `/app/bin/qiro` to it, and renames the desktop file and
icons to the app id. The AppStream file lives in
`assets/linux/io.github.kotikdetka.Qiro.metainfo.xml`; the copy here is a
symlink to it.

Why a repackaged tarball and the reasons for each permission:
[docs/decisions/flatpak.md](../../docs/decisions/flatpak.md).

## Build and run locally (Linux)

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user -y flathub org.flatpak.Builder
cd packaging/flatpak
flatpak run org.flatpak.Builder --user --install --force-clean \
  --install-deps-from=flathub build-dir io.github.kotikdetka.Qiro.yml
flatpak run io.github.kotikdetka.Qiro
```

Lint it:

```sh
flatpak run --command=flatpak-builder-lint org.flatpak.Builder manifest io.github.kotikdetka.Qiro.yml
flatpak run --command=flatpak-builder-lint org.flatpak.Builder repo repo   # after a build with --repo=repo
```

CI (`.github/workflows/flatpak.yml`) does all of this for x86_64 and aarch64 on
every pull request that touches these files, on demand, and on every published
release. It also runs `qiro --version` and `ldd` on every binary inside the
sandbox. The build lint skips the screenshot errors listed in
`lint-exceptions.json`, which only a hosted screenshot mirror satisfies;
pull requests also skip the screenshot URL check, because the screenshots are
linked from `main` and a new one exists there only after the merge.

## Qiro's own repository

Each published release runs `flatpak.yml`, which
builds the manifest for both CPUs, attaches `qiro-linux-<arch>.flatpak` to the
release and asks the site to rebuild. The Pages job runs
`scripts/site-flatpak-repo.sh`: it imports the latest release's bundles into a
fresh OSTree repo signed with `FLATPAK_GPG_KEY`, and publishes

- `https://kotikdetka.github.io/Qiro/flatpak/repo/`, the repo,
- `qiro.flatpakref`, which installs Qiro and the GNOME runtime it needs,
- `qiro.flatpakrepo`, which adds the repo only,
- `qiro.gpg`, the public key (also in `qiro-repo.gpg` here).

The private key lives outside the repo, in
`~/.config/qiro-release/flatpak-signing.asc` on the owner's Mac. Losing it
means a new key, and every user re-adding the remote. For a release from before
this workflow, run `flatpak.yml` by hand with its tag.

## A new release

Nothing to do: `flatpak.yml` runs `bash packaging/flatpak/bump.sh <tag>` on
the published release before it builds. Run the same command and commit it
when the manifest in the repo should name a newer release, for example before
changing the manifest.
