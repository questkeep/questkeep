/**
 * Where a theme variable is used, found by reading the app's own stylesheets: the selectors of
 * the rules whose declarations read it, plus those that read a variable built from it (the soft
 * accent is made from the accent, so the accent also reaches what uses the soft shade).
 * The theme editor shows the selectors in a tooltip and outlines the matching elements of the
 * main window ("Show where it is used").
 */

/** What one style rule says, reduced to what usage needs. */
export interface UsageRule {
  selectors: string[];
  /** Custom properties the rule declares, each with the custom properties its value reads. */
  defines: { name: string; reads: string[] }[];
  /** Custom properties read by the rule's other (real) properties. */
  uses: string[];
}

const VAR = /var\(\s*(--[\w-]+)/g;
const DECLARATION = /([\w-]+)\s*:\s*([^;]+)(?:;|$)/g;

const readsOf = (value: string): string[] => [
  ...new Set([...value.matchAll(VAR)].map((match) => match[1] as string)),
];

/** Splits a selector list at the commas outside parentheses and brackets. */
export function splitSelectors(list: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let current = "";
  for (const char of list) {
    if (char === "(" || char === "[") depth += 1;
    if (char === ")" || char === "]") depth -= 1;
    if (char === "," && depth === 0) {
      parts.push(current.trim());
      current = "";
    } else {
      current += char;
    }
  }
  if (current.trim() !== "") parts.push(current.trim());
  return parts.filter((part) => part !== "");
}

/** A rule from its selector text and declarations text. */
export function ruleOf(selectorText: string, declarations: string): UsageRule {
  const rule: UsageRule = { selectors: splitSelectors(selectorText), defines: [], uses: [] };
  for (const match of declarations.matchAll(DECLARATION)) {
    const property = match[1] as string;
    const reads = readsOf(match[2] as string);
    if (property.startsWith("--")) rule.defines.push({ name: property, reads });
    else rule.uses.push(...reads);
  }
  rule.uses = [...new Set(rule.uses)];
  return rule;
}

function add<K, V>(map: Map<K, Set<V>>, key: K, value: V): void {
  const set = map.get(key) ?? new Set<V>();
  set.add(value);
  map.set(key, set);
}

/** A selector that only carries a theme's variables (`:root[data-theme="x"]`) is not a use. */
const isThemeScope = (selector: string) => /^:root(\[[^\]]*\])*$/.test(selector);

/** The usage of every variable: variable name → selectors, nearest uses first. */
export function usageIndex(rules: readonly UsageRule[]): Map<string, string[]> {
  const direct = new Map<string, Set<string>>();
  /** Variable → the variables whose values are built from it. */
  const builtInto = new Map<string, Set<string>>();
  for (const rule of rules) {
    const selectors = rule.selectors.filter((selector) => !isThemeScope(selector));
    for (const name of rule.uses) for (const selector of selectors) add(direct, name, selector);
    for (const { name, reads } of rule.defines)
      for (const read of reads) add(builtInto, read, name);
  }
  const index = new Map<string, string[]>();
  const names = new Set([...direct.keys(), ...builtInto.keys()]);
  for (const name of names) {
    const found = new Set<string>(direct.get(name) ?? []);
    const seen = new Set<string>([name]);
    let queue = [...(builtInto.get(name) ?? [])];
    while (queue.length > 0) {
      const next: string[] = [];
      for (const other of queue) {
        if (seen.has(other)) continue;
        seen.add(other);
        for (const selector of direct.get(other) ?? []) found.add(selector);
        next.push(...(builtInto.get(other) ?? []));
      }
      queue = next;
    }
    index.set(name, [...found]);
  }
  return index;
}

/** The rules of the document's stylesheets (those the page may read; others are skipped). */
function documentRules(): UsageRule[] {
  const rules: UsageRule[] = [];
  const walk = (list: CSSRuleList) => {
    for (const rule of Array.from(list)) {
      if ("selectorText" in rule && "style" in rule) {
        const style = (rule as CSSStyleRule).style;
        rules.push(ruleOf((rule as CSSStyleRule).selectorText, style.cssText));
      }
      if ("cssRules" in rule) walk((rule as CSSGroupingRule).cssRules);
    }
  };
  for (const sheet of Array.from(document.styleSheets)) {
    try {
      walk(sheet.cssRules);
    } catch {
      // A sheet from another origin cannot be read.
    }
  }
  return rules;
}

let cached: Map<string, string[]> | undefined;

/** The selectors using `name` (read once; the app's own CSS does not change while it runs). */
export function selectorsUsing(name: string): string[] {
  cached ??= usageIndex(documentRules());
  return cached.get(name) ?? [];
}

/** Forgets what was read (tests; a stylesheet that was added later). */
export function resetUsage(): void {
  cached = undefined;
}

/**
 * A selector reduced to the elements it styles: states (`:hover`, `:focus-visible`) and
 * pseudo-elements (`::before`) go, as the outline is for the element itself.
 */
export function elementSelector(selector: string): string {
  return selector
    .replace(
      /::?(hover|focus-visible|focus-within|focus|active|disabled|checked|selected)(?![\w-])/g,
      "",
    )
    .replace(/::[\w-]+(\([^)]*\))?/g, "")
    .replace(/:(before|after|first-line|first-letter)\b/g, "")
    .trim();
}

const isShown = (element: Element) => {
  const box = element.getBoundingClientRect();
  if (box.width === 0 || box.height === 0) return false;
  return getComputedStyle(element).visibility !== "hidden";
};

/** The elements of the page the selectors match that can be seen right now. */
export function shownElements(selectors: readonly string[]): Element[] {
  const found = new Set<Element>();
  for (const selector of selectors) {
    const simple = elementSelector(selector);
    if (simple === "" || simple.startsWith(":root")) continue;
    try {
      for (const element of Array.from(document.querySelectorAll(simple))) {
        if (isShown(element)) found.add(element);
      }
    } catch {
      // A selector this browser cannot parse.
    }
  }
  return [...found];
}

const OUTLINE_MS = 2200;
let outline: HTMLElement | undefined;
let outlineTimer: ReturnType<typeof setTimeout> | undefined;

/** Scrolls `element` into view and draws an outline around it for a moment. */
export function outlineElement(element: Element): void {
  element.scrollIntoView({ block: "center", inline: "center", behavior: "instant" });
  clearTimeout(outlineTimer);
  outline?.remove();
  const box = element.getBoundingClientRect();
  const mark = document.createElement("div");
  mark.className = "locate-outline";
  mark.setAttribute("aria-hidden", "true");
  mark.style.left = `${box.left}px`;
  mark.style.top = `${box.top}px`;
  mark.style.width = `${box.width}px`;
  mark.style.height = `${box.height}px`;
  document.body.append(mark);
  outline = mark;
  outlineTimer = setTimeout(() => {
    mark.remove();
    if (outline === mark) outline = undefined;
  }, OUTLINE_MS);
}

/**
 * Outlines the `index`-th (wrapping) visible element using the selectors. Returns how many there
 * are: 0 when nothing using them is on screen right now.
 */
export function locate(selectors: readonly string[], index: number): number {
  const elements = shownElements(selectors);
  const target = elements[((index % elements.length) + elements.length) % elements.length];
  if (target) outlineElement(target);
  return elements.length;
}
