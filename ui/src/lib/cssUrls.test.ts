import { describe, expect, it } from "vitest";
import { inlineOnly, mapCssUrls, unescapeNameLetters } from "./cssUrls";

const PNG = "data:image/png;base64,AAAA";

const map = (css: string) => mapCssUrls(css, inlineOnly);

describe("mapCssUrls with inline references only (user themes)", () => {
  it("keeps data: URLs and local #id references", () => {
    expect(map(`a { b: url(${PNG}) }`)).toBe(`a { b: url("${PNG}") }`);
    expect(map("a { filter: url( '#blur' ) }")).toBe('a { filter: url("#blur") }');
    expect(map('a { b: image-set("data:image/png;base64,B" 1x) }')).toBe(
      'a { b: image-set("data:image/png;base64,B" 1x) }',
    );
  });

  it("drops every address that loads something from outside", () => {
    for (const reference of [
      "https://evil.example/x.png",
      "HTTP://evil.example/x.png",
      "//evil.example/x.png",
      "/x.png",
      "x.png",
      "qkplugin://localhost/other/a.png",
      "http://qkplugin.localhost/other/a.png",
      "",
    ]) {
      expect(map(`a { b: url(${reference}) }`)).toBe("a { b: none }");
      expect(map(`a { b: url("${reference}") }`)).toBe("a { b: none }");
    }
    expect(map('a { b: image-set("https://e.example/a.png" 1x, url(b.png) 2x) }')).toBe(
      "a { b: image-set(none 1x, none 2x) }",
    );
    expect(map("a { b: -webkit-image-set('https://e.example/a.png' 1x) }")).toBe(
      "a { b: -webkit-image-set(none 1x) }",
    );
    expect(map('a { b: image("https://e.example/a.png") }')).toBe("a { b: image(none) }");
  });

  it("sees through escapes, odd quoting and case", () => {
    // `u\72l` and `\75 rl` are `url` to the browser.
    expect(map("a { b: u\\72l(https://e.example/x) }")).toBe("a { b: none }");
    expect(map("a { b: \\75 rl(https://e.example/x) }")).toBe("a { b: none }");
    expect(map("a { b: URL(https://e.example/x) }")).toBe("a { b: none }");
    expect(map('a { b: url("https://e.example/\\"x") }')).toBe("a { b: none }");
    expect(map("a { b: url(https\\://e.example/x) }")).toBe("a { b: none }");
    expect(map("a { b: url(\n  'https://e.example/x'\n) }")).toBe("a { b: none }");
    // A url() the checks cannot read loads nothing either.
    expect(map("a { b: url('https://e.example/x' junk) }")).toBe(
      "a { b: invalid-url('https://e.example/x' junk) }",
    );
  });

  it("never keeps @import", () => {
    expect(map('@import "https://e.example/a.css"; a { color: red }')).toBe(
      '@x-dropped-import "https://e.example/a.css"; a { color: red }',
    );
    expect(map("@IMPORT url(more.css) screen;")).toBe("@x-dropped-import none screen;");
  });

  it("leaves other CSS alone", () => {
    const css = '.md\\:flex { content: "u\\72l(x)"; } /* url(x) is fine here */ .\\31 0 { }';
    expect(unescapeNameLetters(css)).toBe(css);
    expect(map(".a { color: red; background: none }")).toBe(".a { color: red; background: none }");
  });
});
