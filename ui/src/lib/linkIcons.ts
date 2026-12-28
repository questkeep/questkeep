import { convertFileSrc } from "@tauri-apps/api/core";
import type { Accessor } from "solid-js";
import { createResource } from "./resource";
import { linkIcons } from "./api";
import { store } from "./store";

/**
 * The favicons of links, by link address. The core caches one per site, so frequently used
 * sites are fetched once; asked again when a favicon arrives.
 */
export function createLinkIcons(urls: Accessor<string[]>): Accessor<Map<string, string>> {
  const [icons] = createResource(
    // A string key: the same links in a fresh array load nothing again.
    () => JSON.stringify([store.siteIconsVersion(), ...urls()]),
    (key) => {
      const [version, ...wanted] = JSON.parse(key) as [number, ...string[]];
      return wanted.length === 0
        ? Promise.resolve(new Map<string, string>())
        : Promise.resolve()
            .then(() => linkIcons(wanted))
            .then(
              (files) =>
                new Map(
                  (files ?? []).map((file) => [
                    file.url,
                    `${convertFileSrc(file.path)}?v=${version}`,
                  ]),
                ),
            )
            .catch(() => new Map<string, string>());
    },
  );
  return () => icons() ?? new Map<string, string>();
}
