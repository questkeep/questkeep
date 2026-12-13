// Which git refs may publish the manual to questkeep.github.io. The site always holds the latest
// release, so a tag older than the newest release must not replace it.

const releaseTag = /^v(\d+)\.(\d+)\.(\d+)$/;

function parse(tag) {
  const m = releaseTag.exec(tag);
  return m ? m.slice(1).map(Number) : null;
}

function newer(a, b) {
  return a[0] - b[0] || a[1] - b[1] || a[2] - b[2];
}

/** The newest release tag (vX.Y.Z) among `tags`, or null. */
export function newestRelease(tags) {
  let best = null;
  for (const tag of tags) {
    const v = parse(tag);
    if (v && (best === null || newer(v, parse(best)) > 0)) best = tag;
  }
  return best;
}

/**
 * Why `ref` must not be published, or null if it may: a release tag older than the newest
 * release would replace the latest release's pages with older ones. Branches (main, a branch with
 * a fix for the released pages) may always be published when started by hand.
 */
export function publishRefusal(ref, tags) {
  const name = ref.replace(/^refs\/(heads|tags)\//, "");
  if (!parse(name)) return null;
  const newest = newestRelease(tags);
  if (newest && newer(parse(name), parse(newest)) < 0) {
    return `${name} is older than the newest release ${newest}: the site keeps ${newest}'s pages.`;
  }
  return null;
}
