import { describe, expect, it } from "vitest";
import { sanitizeSvg } from "./safeSvg";

/** The `<svg>` of sanitized markup, as the page would parse it. */
function svgOf(markup: string | null): SVGSVGElement {
  if (markup === null) throw new Error("nothing left");
  const svg = document.createRange().createContextualFragment(markup).querySelector("svg");
  if (!svg) throw new Error("no <svg>");
  return svg;
}

describe("sanitizeSvg", () => {
  it("keeps plain icons, and currentColor with them", () => {
    const icon =
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M4 9h4"/><circle cx="12" cy="12" r="3" fill="currentColor"/></svg>';
    const svg = svgOf(sanitizeSvg(icon));
    expect(svg.getAttribute("stroke")).toBe("currentColor");
    expect(svg.getAttribute("viewBox")).toBe("0 0 24 24");
    expect(svg.querySelector("path")?.getAttribute("d")).toBe("M4 9h4");
    expect(svg.querySelector("circle")?.getAttribute("fill")).toBe("currentColor");
  });

  it("keeps local references: gradients, masks, use of an own symbol", () => {
    const icon =
      '<svg viewBox="0 0 2 2"><defs><linearGradient id="g"><stop offset="0" stop-color="red"/></linearGradient><symbol id="s"><rect width="1" height="1"/></symbol></defs><rect width="2" height="2" fill="url(#g)"/><use href="#s"/></svg>';
    const svg = svgOf(sanitizeSvg(icon));
    expect(svg.querySelector("rect[fill]")?.getAttribute("fill")).toBe("url(#g)");
    expect(svg.querySelector("use")?.getAttribute("href")).toBe("#s");
  });

  it("drops what restyles the app, loads something or runs code", () => {
    const icon = [
      '<svg viewBox="0 0 24 24" onload="alert(1)">',
      "<style>.app{display:none}</style>",
      '<image href="https://evil.example/beacon.png"/>',
      '<foreignObject><div xmlns="http://www.w3.org/1999/xhtml">x</div></foreignObject>',
      '<iframe srcdoc="x"></iframe>',
      '<a href="javascript&#58;alert(1)"><path d="M1 1"/></a>',
      '<use href="https://evil.example/s.svg#x"/>',
      '<use xlink:href="other.svg#x" xmlns:xlink="http://www.w3.org/1999/xlink"/>',
      '<rect width="1" style="fill:red" fill="url(https://evil.example/x)"/>',
      '<circle r="1" filter="url( \'https://evil.example/f\' )" onclick="x()"/>',
      '<set attributeName="href" to="javascript:alert(1)"/>',
      "<script>alert(1)</script>",
      "</svg>",
    ].join("");
    const clean = sanitizeSvg(icon) ?? "";
    const lower = clean.toLowerCase();
    for (const gone of [
      "<style",
      "<image",
      "foreignobject",
      "<iframe",
      "<a",
      "<script",
      "<set",
      "javascript",
      "evil.example",
      "other.svg",
      "onload",
      "onclick",
      "style=",
    ]) {
      expect(lower).not.toContain(gone);
    }
    // What is harmless stays.
    const svg = svgOf(clean);
    expect(svg.querySelector("rect")?.getAttribute("width")).toBe("1");
    expect(svg.querySelector("circle")?.getAttribute("r")).toBe("1");
  });

  it("gives nothing for markup that is no SVG", () => {
    expect(sanitizeSvg("")).toBeNull();
    expect(sanitizeSvg("<p>hi</p>")).toBeNull();
    expect(sanitizeSvg("<script>alert(1)</script>")).toBeNull();
    expect(sanitizeSvg("<style>body{}</style>")).toBeNull();
  });

  it("answers repeated icons from its cache", () => {
    const icon = '<svg viewBox="0 0 1 1"><path d="M0 0"/></svg>';
    expect(sanitizeSvg(icon)).toBe(sanitizeSvg(icon));
  });
});
