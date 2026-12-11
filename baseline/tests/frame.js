import { commands } from "vitest/browser";

export async function script(win, path) {
  const tag = win.document.createElement("script");
  const source = await commands.source(path);
  tag.textContent =
    source.text +
    `
//# sourceURL=${location.origin}${source.path}
`;
  win.document.body.append(tag);
}

export async function frame(markup = "") {
  const element = document.createElement("iframe");
  element.srcdoc = markup;
  const ready = new Promise((resolve) =>
    element.addEventListener("load", resolve, { once: true }),
  );
  document.body.append(element);
  await ready;
  return element.contentWindow;
}
