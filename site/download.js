// Points the page's download links at the files of the latest release. The
// Linux button leads to the Linux part of the page instead: there are a snap,
// a `.deb` and an AppImage for two processors each, and a browser does not say
// which distribution it runs on, so there is no one file to point at.
//
// WHY THE PAGE ASKS AT ALL. An installer's file name carries its version
// (`tpdf_26.10.13_aarch64.dmg`), so no fixed link reaches it, and the release
// page lists it among the updater's `.sig`, `.tar.gz` and `latest.json` files,
// which a reader does not need and has to tell apart. The page asks GitHub's
// public API which files the latest release has and links them.
//
// IF THE ANSWER DOES NOT COME, or does not hold exactly one file for a
// link, the link stays the one it was written with: the release page.
// That is why `installers` answers `null` instead of guessing.
//
// To look at the page before it is published: copy `site/index.html`,
// `site/download.js` and `docs/img/` (as `img/`) into one folder and serve it,
// which is what `.github/workflows/pages.yml` does.

export const LATEST = "https://api.github.com/repos/tstone-1/tpdf/releases/latest";

// Where an installer of this project is downloaded from. A link that does not
// start here is not put on the page.
const DOWNLOADS = "https://github.com/tstone-1/tpdf/releases/download/";

// The end of each installer's name. Whole endings, so that
// `..._x64-setup.exe.sig` is not taken for the installer it signs, and with
// the `_` before `x64`, so that the much larger `..._store-x64-setup.exe` is
// not taken for the regular one. Each name is the end of a link's id on the
// page: `download-` and the name.
const ENDING = {
  mac: "_aarch64.dmg",
  windows: "_x64-setup.exe",
  "windows-offline": "_store-x64-setup.exe",
  "deb-amd64": "_amd64.deb",
  "deb-arm64": "_arm64.deb",
  "appimage-amd64": "_amd64.AppImage",
  "appimage-arm64": "_aarch64.AppImage",
};

/** The files the page links, by the name in their link's id. */
export const FILES = Object.keys(ENDING);

/** The one link among `assets` whose name ends with `ending`, or `null`. */
function only(assets, ending) {
  const links = assets
    .filter((asset) => typeof asset?.name === "string" && asset.name.endsWith(ending))
    .map((asset) => asset.browser_download_url)
    .filter((link) => typeof link === "string" && link.startsWith(DOWNLOADS));
  return links.length === 1 ? links[0] : null;
}

/**
 * The files of one release that the page links, as GitHub's API describes it.
 * A link is `null` when the release does not hold exactly one file for it; `version` is `null` when the tag is not `v` and a version.
 */
export function installers(release) {
  const assets = Array.isArray(release?.assets) ? release.assets : [];
  const tag = typeof release?.tag_name === "string" ? release.tag_name : "";
  return {
    links: Object.fromEntries(FILES.map((file) => [file, only(assets, ENDING[file])])),
    version: /^v\d+\.\d+\.\d+$/.test(tag) ? tag.slice(1) : null,
  };
}

/**
 * Which platform's button to mark as the reader's own, from the browser's user
 * agent, or `null` for one with no build. An Intel Mac cannot be told from an
 * Apple silicon one here, so the button says which Macs it is for. Android
 * says `Linux` too, and has no build.
 */
export function platformOf(agent) {
  if (/Win/.test(agent)) return "windows";
  if (/Mac/.test(agent)) return "mac";
  if (/Linux/.test(agent) && !/Android/.test(agent)) return "linux";
  return null;
}

async function fill() {
  const reply = await fetch(LATEST, { headers: { Accept: "application/vnd.github+json" } });
  if (!reply.ok) return;
  const found = installers(await reply.json());
  for (const file of FILES) {
    const link = found.links[file];
    const button = document.getElementById(`download-${file}`);
    if (link && button) button.href = link;
  }
  const version = document.getElementById("version");
  if (found.version && version) version.textContent = `Version ${found.version}. `;
}

if (typeof document !== "undefined") {
  // The reader's own platform first.
  const here = platformOf(navigator.userAgent);
  if (here) document.getElementById(`download-${here}`)?.classList.add("here");
  fill().catch(() => {});
}
